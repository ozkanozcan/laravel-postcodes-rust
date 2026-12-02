//! The GeoNames postal code file format and the distance helpers of the lookup. No framework, no I/O.
//!
//! The data (<https://download.geonames.org/export/zip/>) is licensed CC BY 4.0, see the `NOTICE` file.

/// A row of a GeoNames postal code file.
#[derive(Debug, Clone, PartialEq)]
pub struct PlaceRecord {
    /// The upper-case ISO country code.
    pub country_code: String,
    /// The postal code as GeoNames writes it (`10115`, `SW1A`, `K1A`).
    pub postal_code: String,
    /// The place name.
    pub place_name: String,
    /// The first order subdivision (state) name.
    pub admin1_name: Option<String>,
    /// The first order subdivision code.
    pub admin1_code: Option<String>,
    /// The second order subdivision (county, province) name.
    pub admin2_name: Option<String>,
    /// The second order subdivision code.
    pub admin2_code: Option<String>,
    /// The third order subdivision (community) name.
    pub admin3_name: Option<String>,
    /// The third order subdivision code.
    pub admin3_code: Option<String>,
    /// The estimated latitude (WGS 84).
    pub latitude: f64,
    /// The estimated longitude (WGS 84).
    pub longitude: f64,
    /// The accuracy of the coordinates: 1 estimated, 4 geonameid, 6 centroid of addresses or shape.
    pub accuracy: Option<i16>,
}

/// Why a line of a GeoNames file was rejected.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ParseError {
    /// The line has fewer than the 11 required tab-separated fields.
    #[error("expected at least 11 tab-separated fields, found {0}")]
    FieldCount(usize),
    /// The country code, postal code or place name is empty or too long.
    #[error("the {0} field is empty or too long")]
    Field(&'static str),
    /// The latitude or longitude is not a number in range.
    #[error("the coordinates are not valid")]
    Coordinates,
}

const MAX_POSTAL_CODE: usize = 20;
const MAX_PLACE: usize = 180;
const MAX_ADMIN_NAME: usize = 100;
const MAX_ADMIN_CODE: usize = 20;

fn optional(field: Option<&str>, limit: usize) -> Option<String> {
    let field = field?.trim();

    (!field.is_empty() && field.chars().count() <= limit).then(|| field.to_owned())
}

/// Parse one line of a GeoNames postal code file (tab separated, UTF-8).
///
/// # Errors
///
/// The line has too few fields, an empty or oversized required field, or unusable coordinates. Optional fields that
/// are oversized are dropped instead of failing the line.
pub fn parse_line(line: &str) -> Result<PlaceRecord, ParseError> {
    let fields: Vec<&str> = line.trim_end_matches(['\r', '\n']).split('\t').collect();

    if fields.len() < 11 {
        return Err(ParseError::FieldCount(fields.len()));
    }

    let required = |value: &str, name: &'static str, limit: usize| {
        let value = value.trim();

        if value.is_empty() || value.chars().count() > limit {
            Err(ParseError::Field(name))
        } else {
            Ok(value.to_owned())
        }
    };
    let country_code = required(fields[0], "country code", 2)?.to_ascii_uppercase();
    let postal_code = required(fields[1], "postal code", MAX_POSTAL_CODE)?;
    let place_name = required(fields[2], "place name", MAX_PLACE)?;
    let latitude: f64 = fields[9].trim().parse().map_err(|_| ParseError::Coordinates)?;
    let longitude: f64 = fields[10].trim().parse().map_err(|_| ParseError::Coordinates)?;

    if !(-90.0..=90.0).contains(&latitude) || !(-180.0..=180.0).contains(&longitude) {
        return Err(ParseError::Coordinates);
    }

    Ok(PlaceRecord {
        country_code,
        postal_code,
        place_name,
        admin1_name: optional(fields.get(3).copied(), MAX_ADMIN_NAME),
        admin1_code: optional(fields.get(4).copied(), MAX_ADMIN_CODE),
        admin2_name: optional(fields.get(5).copied(), MAX_ADMIN_NAME),
        admin2_code: optional(fields.get(6).copied(), MAX_ADMIN_CODE),
        admin3_name: optional(fields.get(7).copied(), MAX_ADMIN_NAME),
        admin3_code: optional(fields.get(8).copied(), MAX_ADMIN_CODE),
        latitude,
        longitude,
        accuracy: fields.get(11).and_then(|value| value.trim().parse().ok()),
    })
}

/// The mean radius of the earth in kilometres.
pub const EARTH_RADIUS_KM: f64 = 6371.0088;

/// The great-circle distance between two points in kilometres (haversine).
#[must_use]
pub fn distance_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let (lat1, lat2) = (lat1.to_radians(), lat2.to_radians());
    let d_lat = lat2 - lat1;
    let d_lon = (lon2 - lon1).to_radians();
    let a = (d_lat / 2.0).sin().powi(2) + lat1.cos() * lat2.cos() * (d_lon / 2.0).sin().powi(2);

    2.0 * EARTH_RADIUS_KM * a.sqrt().min(1.0).asin()
}

/// A rectangle in degrees that contains every point within a radius of a centre.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BoundingBox {
    /// The southern edge.
    pub min_lat: f64,
    /// The northern edge.
    pub max_lat: f64,
    /// The western edge. When it is greater than `max_lon`, the box crosses the antimeridian.
    pub min_lon: f64,
    /// The eastern edge.
    pub max_lon: f64,
}

impl BoundingBox {
    /// The box around a centre. Within the radius of a pole the box spans every longitude.
    #[must_use]
    pub fn around(lat: f64, lon: f64, radius_km: f64) -> Self {
        let d_lat = (radius_km / EARTH_RADIUS_KM).to_degrees();
        let min_lat = (lat - d_lat).max(-90.0);
        let max_lat = (lat + d_lat).min(90.0);

        if min_lat <= -90.0 || max_lat >= 90.0 {
            return Self {
                min_lat,
                max_lat,
                min_lon: -180.0,
                max_lon: 180.0,
            };
        }

        let d_lon = (radius_km / (EARTH_RADIUS_KM * lat.to_radians().cos())).to_degrees();

        if d_lon >= 180.0 {
            return Self {
                min_lat,
                max_lat,
                min_lon: -180.0,
                max_lon: 180.0,
            };
        }

        let wrap = |value: f64| {
            if value < -180.0 {
                value + 360.0
            } else if value > 180.0 {
                value - 360.0
            } else {
                value
            }
        };

        Self {
            min_lat,
            max_lat,
            min_lon: wrap(lon - d_lon),
            max_lon: wrap(lon + d_lon),
        }
    }

    /// Whether the box crosses the antimeridian (its longitude range is two pieces).
    #[must_use]
    pub fn wraps(&self) -> bool {
        self.min_lon > self.max_lon
    }
}
