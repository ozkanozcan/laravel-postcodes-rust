//! The optional lookup, behind the `lookup` feature: postal codes with place names, regions and coordinates in your
//! own database, imported from GeoNames.
//!
//! - `postcodes:install --country=DE,FR,US` downloads `https://download.geonames.org/export/zip/{CC}.zip` and
//!   upserts it into the `postcodes` table, recording the date of the file in `postcode_imports`.
//! - [`PostcodeLookup`] finds places by postal code, searches them by prefix and lists the nearby postal codes.
//!
//! The data is licensed CC BY 4.0 by GeoNames, see the `NOTICE` file; credit GeoNames where you show it.
//!
//! # United Kingdom
//!
//! Only `GB.zip` is ever downloaded: the outward codes (`SW1A`, `M1`). The full postcode file (`GB_full.csv.zip`)
//! contains Royal Mail data under a separate copyright, so this crate neither downloads nor reads it. The same
//! holds for the Netherlands and Canada: GeoNames publishes only the first part of their codes in the plain file.
//! [`PostcodeLookup::find`] falls back to that first part, so a full `SW1A 1AA` finds the `SW1A` row.

mod commands;
mod download;
mod install;
mod models;
mod service;
mod unpack;

pub use commands::{install_postcodes, postcodes_status};
pub use install::InstallReport;
pub use models::{Postcode, PostcodeImport};
pub use service::{Nearby, PostcodeLookup};

use crate::error::PostcodeError;

/// Why an import failed.
#[derive(Debug, thiserror::Error)]
pub enum ImportError {
    /// The country code is not one this crate knows, or is not two letters.
    #[error("[{0}] is not a known country code")]
    InvalidCountry(String),
    /// GeoNames has no postal code file for this country.
    #[error("GeoNames has no postal code file for {0}")]
    NotAvailable(String),
    /// The server answered with an unexpected status.
    #[error("the download failed with HTTP status {0}")]
    Status(u16),
    /// The request failed (connection, TLS, timeout).
    #[error("the download failed: {0}")]
    Http(String),
    /// The download or the unpacked file is larger than the configured limit.
    #[error("the file is larger than the limit of {0} bytes")]
    TooLarge(u64),
    /// The file is not a usable zip archive, or does not contain `{CC}.txt`.
    #[error("the archive is not usable: {0}")]
    Archive(String),
    /// A line is longer than any valid row.
    #[error("a line of the file is too long")]
    LineTooLong,
    /// Reading or writing a local file failed.
    #[error("file error: {0}")]
    Io(String),
    /// The database refused a write.
    #[error("database error: {0}")]
    Database(String),
}

impl From<PostcodeError> for ImportError {
    fn from(error: PostcodeError) -> Self {
        Self::InvalidCountry(error.to_string())
    }
}

/// Check a country code for an import and return it in upper case. Only two-letter codes of the rule table pass, so
/// the download name can only ever be `{CC}.zip` and never a file such as `GB_full.csv.zip` or `allCountries.zip`.
///
/// # Errors
///
/// [`ImportError::InvalidCountry`] for anything else.
pub fn check_country(iso: &str) -> Result<String, ImportError> {
    let iso = iso.trim().to_ascii_uppercase();
    let iso = if iso == "UK" { "GB".to_owned() } else { iso };

    if iso.len() == 2 && iso.bytes().all(|byte| byte.is_ascii_uppercase()) && crate::country(&iso).is_some() {
        Ok(iso)
    } else {
        Err(ImportError::InvalidCountry(iso))
    }
}
