use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use tokio::io::AsyncWriteExt;

use crate::integration::PostcodesConfig;
use crate::lookup::ImportError;

static COUNTER: AtomicU64 = AtomicU64::new(0);

/// A downloaded file in the temp directory, removed when dropped.
#[derive(Debug)]
pub(crate) struct Download {
    pub path: PathBuf,
    pub url: String,
    pub source_date: Option<String>,
}

impl Drop for Download {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

fn client(config: &PostcodesConfig) -> Result<reqwest::Client, ImportError> {
    if rustls::crypto::CryptoProvider::get_default().is_none() {
        // rustls deprecates the ring provider (no post-quantum key exchange), but the
        // alternative compiles aws-lc's C sources, which laravel-rust avoids too.
        #[allow(deprecated)]
        let _ = rustls::crypto::ring::default_provider().install_default();
    }

    reqwest::Client::builder()
        .timeout(config.timeout.into())
        .connect_timeout(config.connect_timeout.into())
        .redirect(reqwest::redirect::Policy::limited(3))
        .user_agent(concat!("laravel-postcodes/", env!("CARGO_PKG_VERSION")))
        .build()
        .map_err(|error| ImportError::Http(error.without_url().to_string()))
}

/// The URL of a country file. `iso` must have passed [`check_country`](crate::lookup::check_country).
pub(crate) fn url(config: &PostcodesConfig, iso: &str) -> String {
    format!("{}/{iso}.zip", config.geonames_url.trim_end_matches('/'))
}

/// Stream `{base}/{CC}.zip` into a temp file. Nothing is kept in memory but one chunk.
pub(crate) async fn download(config: &PostcodesConfig, iso: &str) -> Result<Download, ImportError> {
    let url = url(config, iso);
    let mut response = client(config)?
        .get(&url)
        .send()
        .await
        .map_err(|error| ImportError::Http(error.without_url().to_string()))?;
    let status = response.status();

    if status == reqwest::StatusCode::NOT_FOUND {
        return Err(ImportError::NotAvailable(iso.to_owned()));
    }

    if !status.is_success() {
        return Err(ImportError::Status(status.as_u16()));
    }

    let limit = config.max_download_bytes;

    if response.content_length().is_some_and(|length| length > limit) {
        return Err(ImportError::TooLarge(limit));
    }

    let source_date = response
        .headers()
        .get(reqwest::header::LAST_MODIFIED)
        .and_then(|value| value.to_str().ok())
        .and_then(|value| httpdate::parse_http_date(value).ok())
        .and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map(|elapsed| date_from_unix(elapsed.as_secs()));
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |elapsed| elapsed.subsec_nanos());
    let path = std::env::temp_dir().join(format!(
        "laravel-postcodes-{}-{nanos}-{}-{iso}.zip",
        std::process::id(),
        COUNTER.fetch_add(1, Ordering::Relaxed)
    ));
    let mut file = tokio::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&path)
        .await
        .map_err(|error| ImportError::Io(error.to_string()))?;
    // From here on the guard removes the file, whatever happens.
    let download = Download { path, url, source_date };
    let mut written = 0_u64;

    while let Some(chunk) = response
        .chunk()
        .await
        .map_err(|error| ImportError::Http(error.without_url().to_string()))?
    {
        written += chunk.len() as u64;

        if written > limit {
            return Err(ImportError::TooLarge(limit));
        }

        file.write_all(&chunk)
            .await
            .map_err(|error| ImportError::Io(error.to_string()))?;
    }

    file.flush().await.map_err(|error| ImportError::Io(error.to_string()))?;

    Ok(download)
}

/// `YYYY-MM-DD` for a Unix timestamp (proleptic Gregorian, UTC).
pub(crate) fn date_from_unix(seconds: u64) -> String {
    let days = i64::try_from(seconds / 86_400).unwrap_or(0) + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era = (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_index = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_index + 2) / 5 + 1;
    let month = if month_index < 10 {
        month_index + 3
    } else {
        month_index - 9
    };
    let year = year_of_era + era * 400 + i64::from(month <= 2);

    format!("{year:04}-{month:02}-{day:02}")
}

#[cfg(test)]
mod tests {
    use super::date_from_unix;

    #[test]
    fn converts_unix_time_to_a_date() {
        assert_eq!(date_from_unix(0), "1970-01-01");
        assert_eq!(date_from_unix(951_782_400), "2000-02-29");
        assert_eq!(date_from_unix(1_796_083_200), "2026-12-01");
        assert_eq!(date_from_unix(4_102_444_799), "2099-12-31");
    }
}
