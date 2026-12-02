use std::collections::HashMap;

use ::laravel::db::{self, col, values};

use crate::geonames::PlaceRecord;
use crate::integration::PostcodesConfig;
use crate::lookup::download::download;
use crate::lookup::unpack::read_country;
use crate::lookup::{ImportError, check_country};

/// What an import did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallReport {
    /// The country.
    pub country: String,
    /// Rows read from the file and written (new or updated).
    pub rows: u64,
    /// Lines of the file that were not valid rows and were left out.
    pub skipped: u64,
    /// How many rows the country has in the table afterwards.
    pub total: u64,
    /// The date of the downloaded file (`YYYY-MM-DD`), when the server told.
    pub source_date: Option<String>,
    /// Where the file was downloaded from.
    pub source_url: String,
}

fn remember(slot: &std::sync::Mutex<Option<ImportError>>, error: ImportError) {
    if let Ok(mut slot) = slot.lock() {
        *slot = Some(error);
    }
}

fn database(error: impl std::fmt::Display) -> ImportError {
    ImportError::Database(error.to_string())
}

/// Download a country file from GeoNames and upsert it into the `postcodes` table, in one transaction: a failed
/// download, a damaged archive or a database error leaves the table as it was.
///
/// With `replace`, the country's rows are deleted first (inside the same transaction), so postal codes that GeoNames
/// has dropped disappear. Without it, rows are only added and updated.
pub(crate) async fn install(config: &PostcodesConfig, iso: &str, replace: bool) -> Result<InstallReport, ImportError> {
    let iso = check_country(iso)?;
    let download = download(config, &iso).await?;
    let batch = usize::try_from(config.batch_size.clamp(1, 2_000)).unwrap_or(500);
    let max_unpacked = config.max_unpacked_bytes;
    let (sender, mut receiver) = tokio::sync::mpsc::channel::<Vec<PlaceRecord>>(2);
    let path = download.path.clone();
    let reader_iso = iso.clone();
    // Parsing is blocking work: it runs on its own thread and hands over one batch at a time.
    let reader = tokio::task::spawn_blocking(move || {
        read_country(&path, &reader_iso, batch, max_unpacked, |rows| {
            sender.blocking_send(rows).is_ok()
        })
    });
    let failure = std::sync::Mutex::new(None::<ImportError>);
    let outcome = db::transaction(async |_| {
        if replace {
            db::table("postcodes")
                .filter(col("country_code").eq(iso.as_str()))
                .delete()
                .await?;
        }

        while let Some(rows) = receiver.recv().await {
            if let Err(error) = write_batch(rows).await {
                remember(&failure, database(&error));

                return Err(error);
            }
        }

        // The channel is closed: the reader has finished. A damaged archive rolls the whole import back.
        let stats = match reader.await {
            Ok(Ok(stats)) => stats,
            Ok(Err(error)) => {
                remember(&failure, error);

                return Err(::laravel::Error::msg("the import was aborted"));
            }
            Err(error) => {
                remember(&failure, ImportError::Io(error.to_string()));

                return Err(::laravel::Error::msg("the import was aborted"));
            }
        };

        if stats.rows == 0 {
            remember(&failure, ImportError::Archive("the file has no valid rows".to_owned()));

            return Err(::laravel::Error::msg("the import was aborted"));
        }

        let total = db::table("postcodes")
            .filter(col("country_code").eq(iso.as_str()))
            .count()
            .await?;

        db::table("postcode_imports")
            .upsert(
                [values! {
                    country_code: iso.as_str(),
                    source_date: download.source_date.clone(),
                    source_url: download.url.clone(),
                    row_count: i64::try_from(total).unwrap_or(i64::MAX),
                    imported_at: ::laravel::now().timestamp(),
                }],
                ["country_code"],
                ["source_date", "source_url", "row_count", "imported_at"],
            )
            .await?;

        Ok((stats, total))
    })
    .await;

    match outcome {
        Ok((stats, total)) => Ok(InstallReport {
            country: iso,
            rows: stats.rows,
            skipped: stats.skipped,
            total,
            source_date: download.source_date.clone(),
            source_url: download.url.clone(),
        }),
        Err(error) => Err(failure.into_inner().ok().flatten().unwrap_or_else(|| database(error))),
    }
}

/// Upsert one batch. Rows with the same key inside a batch are collapsed to the last one, because PostgreSQL refuses
/// to update a row twice in one statement.
async fn write_batch(rows: Vec<PlaceRecord>) -> ::laravel::Result<()> {
    let mut unique: HashMap<(String, String, String), PlaceRecord> = HashMap::with_capacity(rows.len());

    for row in rows {
        unique.insert(
            (
                row.country_code.clone(),
                row.postal_code.clone(),
                row.place_name.clone(),
            ),
            row,
        );
    }

    let rows: Vec<_> = unique
        .into_values()
        .map(|row| {
            values! {
                country_code: row.country_code,
                postal_code: row.postal_code,
                place_name: row.place_name,
                admin1_name: row.admin1_name,
                admin1_code: row.admin1_code,
                admin2_name: row.admin2_name,
                admin2_code: row.admin2_code,
                admin3_name: row.admin3_name,
                admin3_code: row.admin3_code,
                latitude: row.latitude,
                longitude: row.longitude,
                accuracy: row.accuracy,
            }
        })
        .collect();

    db::table("postcodes")
        .upsert(
            rows,
            ["country_code", "postal_code", "place_name"],
            [
                "admin1_name",
                "admin1_code",
                "admin2_name",
                "admin2_code",
                "admin3_name",
                "admin3_code",
                "latitude",
                "longitude",
                "accuracy",
            ],
        )
        .await?;

    Ok(())
}
