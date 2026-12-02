use ::laravel::model::model;
use ::laravel::time::Timestamp;

/// A postal code with a place, imported from GeoNames. One row per place of a postal code.
///
/// The `postcodes` table is created by the package's migration and filled by `postcodes:install`.
#[model(table = "postcodes")]
pub struct Postcode {
    pub id: i64,
    /// The upper-case ISO country code.
    pub country_code: String,
    /// The postal code as GeoNames writes it. For `GB`, `CA`, `NL`, `IE` and a few more countries this is only the
    /// first part (`SW1A`, `K1A`, `1234`).
    pub postal_code: String,
    pub place_name: String,
    /// The first order subdivision, for example the state.
    pub admin1_name: Option<String>,
    pub admin1_code: Option<String>,
    /// The second order subdivision, for example the county.
    pub admin2_name: Option<String>,
    pub admin2_code: Option<String>,
    /// The third order subdivision, for example the community.
    pub admin3_name: Option<String>,
    pub admin3_code: Option<String>,
    /// The estimated latitude (WGS 84).
    pub latitude: f64,
    /// The estimated longitude (WGS 84).
    pub longitude: f64,
    /// 1 estimated, 4 geonameid, 6 centroid of addresses or shape.
    pub accuracy: Option<i16>,
}

/// The record of an import: which country, which file date, how many rows.
///
/// The `postcode_imports` table is created by the package's migration.
#[model(table = "postcode_imports")]
pub struct PostcodeImport {
    pub id: i64,
    pub country_code: String,
    /// The date of the downloaded file (`YYYY-MM-DD`), from the `Last-Modified` header. `None` when the server sent
    /// none.
    pub source_date: Option<String>,
    pub source_url: String,
    /// How many rows the country has after the import.
    pub row_count: i64,
    pub imported_at: Timestamp,
}
