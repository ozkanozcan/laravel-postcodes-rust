use ::laravel::config::Section;
use ::laravel::time::ExactDuration;

/// The `postcodes` configuration section, read from the environment.
///
/// Change single fields in `src/app.rs` with `config.section_mut::<PostcodesConfig>().batch_size = 1000`. Validation
/// and formatting need no configuration; the download settings are used by `postcodes:install` (feature `lookup`).
#[derive(Debug, Clone, Section)]
pub struct PostcodesConfig {
    /// The country the [`PostcodeFormatter`](crate::PostcodeFormatter) assumes when none is given, as an ISO 3166-1
    /// alpha-2 code. Booting fails when the code is not known.
    #[env("POSTCODES_DEFAULT_COUNTRY")]
    pub default_country: Option<String>,
    /// The GeoNames postal code download directory, without a trailing slash. Files are fetched as `{url}/{CC}.zip`.
    /// Change it for a mirror or a test server.
    #[env("POSTCODES_GEONAMES_URL", default = "https://download.geonames.org/export/zip")]
    pub geonames_url: String,
    /// The most seconds a download may take.
    #[env("POSTCODES_TIMEOUT", seconds, default = 300)]
    pub timeout: ExactDuration,
    /// The most seconds to wait for the connection.
    #[env("POSTCODES_CONNECT_TIMEOUT", seconds, default = 15)]
    pub connect_timeout: ExactDuration,
    /// How many rows are written with one upsert statement. Keep it below the parameter limit of your database
    /// divided by 12 (SQLite 32,766, PostgreSQL and MySQL 65,535).
    #[env("POSTCODES_BATCH_SIZE", default = 500)]
    pub batch_size: u32,
    /// The largest download in bytes. The biggest country file (the United States) is about 1 MB.
    #[env("POSTCODES_MAX_DOWNLOAD_BYTES", default = 100_000_000)]
    pub max_download_bytes: u64,
    /// The largest unpacked country file in bytes, a guard against zip bombs.
    #[env("POSTCODES_MAX_UNPACKED_BYTES", default = 500_000_000)]
    pub max_unpacked_bytes: u64,
}
