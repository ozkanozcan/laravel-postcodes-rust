use ::laravel::db::{self, col};

use crate::geonames::{BoundingBox, distance_km};
use crate::integration::PostcodesConfig;
use crate::lookup::install::{InstallReport, install};
use crate::lookup::models::{Postcode, PostcodeImport};
use crate::lookup::{ImportError, check_country};

/// A postal code near a point, with its distance.
#[derive(Debug, Clone)]
pub struct Nearby {
    /// The postal code row.
    pub postcode: Postcode,
    /// The distance to the point in kilometres (great circle).
    pub distance_km: f64,
}

/// Finds places by postal code, searches them and lists the nearby postal codes, in the tables that
/// `postcodes:install` fills. Resolve it from the container; the provider registers a singleton.
///
/// ```ignore
/// let lookup = laravel::resolve::<PostcodeLookup>().await?;
///
/// for place in lookup.find("DE", "10115").await? {
///     println!("{} ({:?}) at {}, {}", place.place_name, place.admin1_name, place.latitude, place.longitude);
/// }
/// ```
#[derive(Debug, Clone)]
pub struct PostcodeLookup {
    config: PostcodesConfig,
}

fn country_code(iso: &str) -> String {
    let iso = iso.trim().to_ascii_uppercase();

    if iso == "UK" { "GB".to_owned() } else { iso }
}

fn invalid(message: &str) -> ::laravel::Error {
    ::laravel::Error::new(422, std::io::Error::other(message.to_owned()))
}

impl PostcodeLookup {
    /// A service with this configuration. The service provider registers one built from the environment.
    #[must_use]
    pub const fn new(config: PostcodesConfig) -> Self {
        Self { config }
    }

    /// The configuration in use.
    #[must_use]
    pub const fn config(&self) -> &PostcodesConfig {
        &self.config
    }

    /// Download a country from GeoNames into the database. See [`InstallReport`]; `replace` deletes the country's
    /// rows first. Only `{CC}.zip` is requested, never a full file: for `GB` that is the outward codes.
    ///
    /// # Errors
    ///
    /// The country is unknown, the download or the archive is not usable, or the database refused the rows. The
    /// table is unchanged in every case.
    pub async fn install(&self, country: &str, replace: bool) -> Result<InstallReport, ImportError> {
        install(&self.config, country, replace).await
    }

    /// Find the places of a postal code.
    ///
    /// The value is written the way GeoNames writes the country's codes first (`sw1a1aa` becomes `SW1A 1AA`); when
    /// that finds nothing, the compact form and the part before the first space or hyphen are tried. That is how a
    /// full British, Canadian, Dutch or Irish code finds the row of its first part, and `90210-1234` finds `90210`.
    ///
    /// # Errors
    ///
    /// The database query failed.
    pub async fn find(&self, country: &str, code: &str) -> ::laravel::Result<Vec<Postcode>> {
        let iso = country_code(country);
        let tidy = code
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ")
            .to_ascii_uppercase();
        let canonical = crate::format(&iso, code).unwrap_or(tidy);
        let mut candidates = vec![canonical.clone()];
        let compact: String = canonical.chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        let first = canonical.split([' ', '-']).next().unwrap_or_default().to_owned();

        for candidate in [compact, first] {
            if !candidate.is_empty() && !candidates.contains(&candidate) {
                candidates.push(candidate);
            }
        }

        for candidate in candidates {
            let rows = self.find_exact(&iso, &candidate).await?;

            if !rows.is_empty() {
                return Ok(rows);
            }
        }

        Ok(Vec::new())
    }

    /// The places whose postal code is exactly this value (trimmed, upper-cased, nothing else changed).
    ///
    /// # Errors
    ///
    /// The database query failed.
    pub async fn find_exact(&self, country: &str, code: &str) -> ::laravel::Result<Vec<Postcode>> {
        Postcode::query()
            .filter(
                Postcode::country_code.eq(country_code(country))
                    & Postcode::postal_code.eq(code.trim().to_ascii_uppercase()),
            )
            .order_by(Postcode::place_name.asc())
            .order_by(Postcode::id.asc())
            .get()
            .await
    }

    /// Places whose name starts with the text, optionally in one country, ordered by name. `%` and `_` in the text
    /// are matched literally.
    ///
    /// # Errors
    ///
    /// The database query failed.
    pub async fn search_places(
        &self,
        country: Option<&str>,
        prefix: &str,
        limit: u64,
    ) -> ::laravel::Result<Vec<Postcode>> {
        let prefix = prefix.trim();

        if prefix.is_empty() {
            return Ok(Vec::new());
        }

        let query = Postcode::query().filter(Postcode::place_name.starts_with(prefix));
        let query = match country {
            Some(country) => query.filter(Postcode::country_code.eq(country_code(country))),
            None => query,
        };

        query
            .order_by(Postcode::place_name.asc())
            .order_by(Postcode::postal_code.asc())
            .limit(limit)
            .get()
            .await
    }

    /// Postal codes that start with the text, optionally in one country, ordered by code. The text is trimmed and
    /// upper-cased.
    ///
    /// # Errors
    ///
    /// The database query failed.
    pub async fn search_postal_codes(
        &self,
        country: Option<&str>,
        prefix: &str,
        limit: u64,
    ) -> ::laravel::Result<Vec<Postcode>> {
        let prefix = prefix.trim().to_ascii_uppercase();

        if prefix.is_empty() {
            return Ok(Vec::new());
        }

        let query = Postcode::query().filter(Postcode::postal_code.starts_with(prefix));
        let query = match country {
            Some(country) => query.filter(Postcode::country_code.eq(country_code(country))),
            None => query,
        };

        query
            .order_by(Postcode::postal_code.asc())
            .order_by(Postcode::place_name.asc())
            .limit(limit)
            .get()
            .await
    }

    /// The postal codes within `radius_km` of a point, nearest first, at most `limit` of them, optionally in one
    /// country. The database narrows the rows with a bounding box, the distance (haversine) is then computed exactly.
    ///
    /// # Errors
    ///
    /// The coordinates or the radius are out of range (a 422 error), or the database query failed.
    pub async fn nearby(
        &self,
        latitude: f64,
        longitude: f64,
        radius_km: f64,
        limit: usize,
        country: Option<&str>,
    ) -> ::laravel::Result<Vec<Nearby>> {
        if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
            return Err(invalid("The coordinates are out of range."));
        }

        if !radius_km.is_finite() || radius_km < 0.0 {
            return Err(invalid("The radius must be zero or more kilometres."));
        }

        let bounds = BoundingBox::around(latitude, longitude, radius_km);
        let longitudes = if bounds.wraps() {
            Postcode::longitude.ge(bounds.min_lon) | Postcode::longitude.le(bounds.max_lon)
        } else {
            Postcode::longitude.ge(bounds.min_lon) & Postcode::longitude.le(bounds.max_lon)
        };
        let query = Postcode::query()
            .filter(Postcode::latitude.ge(bounds.min_lat) & Postcode::latitude.le(bounds.max_lat) & longitudes);
        let query = match country {
            Some(country) => query.filter(Postcode::country_code.eq(country_code(country))),
            None => query,
        };
        let mut found: Vec<Nearby> = query
            .get()
            .await?
            .into_iter()
            .map(|postcode| Nearby {
                distance_km: distance_km(latitude, longitude, postcode.latitude, postcode.longitude),
                postcode,
            })
            .filter(|nearby| nearby.distance_km <= radius_km)
            .collect();

        found.sort_by(|a, b| {
            a.distance_km
                .total_cmp(&b.distance_km)
                .then_with(|| a.postcode.id.cmp(&b.postcode.id))
        });
        found.truncate(limit);

        Ok(found)
    }

    /// The postal codes near another postal code (the first place [`find`](Self::find) returns), nearest first,
    /// without the code itself. Empty when the code is not in the database.
    ///
    /// # Errors
    ///
    /// The radius is out of range, or the database query failed.
    pub async fn nearby_postal_code(
        &self,
        country: &str,
        code: &str,
        radius_km: f64,
        limit: usize,
    ) -> ::laravel::Result<Vec<Nearby>> {
        let Some(origin) = self.find(country, code).await?.into_iter().next() else {
            return Ok(Vec::new());
        };
        let mut found = self
            .nearby(
                origin.latitude,
                origin.longitude,
                radius_km,
                limit.saturating_add(1),
                Some(country),
            )
            .await?;

        found.retain(|nearby| nearby.postcode.postal_code != origin.postal_code);
        found.truncate(limit);

        Ok(found)
    }

    /// The import records, one per installed country, ordered by country.
    ///
    /// # Errors
    ///
    /// The database query failed.
    pub async fn status(&self) -> ::laravel::Result<Vec<PostcodeImport>> {
        PostcodeImport::query()
            .order_by(PostcodeImport::country_code.asc())
            .get()
            .await
    }

    /// Whether a country has been imported.
    ///
    /// # Errors
    ///
    /// The country code is invalid or the database query failed.
    pub async fn is_installed(&self, country: &str) -> ::laravel::Result<bool> {
        let iso = check_country(country).map_err(|error| invalid(&error.to_string()))?;

        Ok(db::table("postcode_imports")
            .filter(col("country_code").eq(iso))
            .count()
            .await?
            > 0)
    }
}
