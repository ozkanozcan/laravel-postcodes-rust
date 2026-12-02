//! The GeoNames row parser and the distance helpers (no framework, no database).

use laravel_postcodes::geonames::{BoundingBox, ParseError, distance_km, parse_line};

#[test]
fn parses_a_full_row() {
    let row = parse_line(
        "DE\t80331\tMünchen\tBayern\tBY\tOberbayern\t091\tMünchen, Landeshauptstadt\t09162000\t48.1372\t11.5755\t4\n",
    )
    .expect("a valid row");

    assert_eq!(row.country_code, "DE");
    assert_eq!(row.postal_code, "80331");
    assert_eq!(row.place_name, "München");
    assert_eq!(row.admin1_name.as_deref(), Some("Bayern"));
    assert_eq!(row.admin1_code.as_deref(), Some("BY"));
    assert_eq!(row.admin2_name.as_deref(), Some("Oberbayern"));
    assert_eq!(row.admin3_code.as_deref(), Some("09162000"));
    assert!((row.latitude - 48.1372).abs() < 1e-9);
    assert_eq!(row.accuracy, Some(4));
}

#[test]
fn optional_fields_may_be_empty_or_missing() {
    let row = parse_line("FJ\t0001\tSuva\t\t\t\t\t\t\t-18.14\t178.44").expect("eleven fields are enough");

    assert_eq!(row.admin1_name, None);
    assert_eq!(row.accuracy, None);
    assert!((row.longitude - 178.44).abs() < 1e-9);
    // CRLF line ends and lower-case country codes are fine.
    assert_eq!(
        parse_line("de\t10115\tBerlin\t\t\t\t\t\t\t52.5\t13.4\t1\r\n")
            .unwrap()
            .country_code,
        "DE"
    );
}

#[test]
fn rejects_bad_rows() {
    assert_eq!(parse_line("nonsense"), Err(ParseError::FieldCount(1)));
    assert_eq!(parse_line(""), Err(ParseError::FieldCount(1)));
    assert_eq!(
        parse_line("DE\t\tX\t\t\t\t\t\t\t1\t1\t1"),
        Err(ParseError::Field("postal code"))
    );
    assert_eq!(
        parse_line("DE\t1\t\t\t\t\t\t\t\t1\t1\t1"),
        Err(ParseError::Field("place name"))
    );
    assert_eq!(
        parse_line("DEU\t1\tX\t\t\t\t\t\t\t1\t1\t1"),
        Err(ParseError::Field("country code"))
    );
    assert_eq!(
        parse_line("DE\t1\tX\t\t\t\t\t\t\t95\t1\t1"),
        Err(ParseError::Coordinates)
    );
    assert_eq!(
        parse_line("DE\t1\tX\t\t\t\t\t\t\t1\t181\t1"),
        Err(ParseError::Coordinates)
    );
    assert_eq!(
        parse_line("DE\t1\tX\t\t\t\t\t\t\tnan\t1\t1"),
        Err(ParseError::Coordinates)
    );
    let long = "X".repeat(181);
    assert_eq!(
        parse_line(&format!("DE\t1\t{long}\t\t\t\t\t\t\t1\t1\t1")),
        Err(ParseError::Field("place name"))
    );
    // An oversized optional field is dropped, the row survives.
    let row = parse_line(&format!("DE\t1\tX\t{}\t\t\t\t\t\t1\t1\t1", "Y".repeat(101))).unwrap();
    assert_eq!(row.admin1_name, None);
}

#[test]
fn computes_great_circle_distances() {
    // London to Paris is about 344 km, Sydney to Auckland about 2156 km.
    let london_paris = distance_km(51.5074, -0.1278, 48.8566, 2.3522);
    let sydney_auckland = distance_km(-33.8688, 151.2093, -36.8485, 174.7633);

    assert!((london_paris - 343.5).abs() < 2.0, "{london_paris}");
    assert!((sydney_auckland - 2156.0).abs() < 10.0, "{sydney_auckland}");
    assert!(distance_km(10.0, 10.0, 10.0, 10.0) < 1e-9);
    // Across the antimeridian the short way counts.
    assert!(distance_km(0.0, 179.5, 0.0, -179.5) < 112.0);
    // Antipodes are half the circumference.
    assert!((distance_km(0.0, 0.0, 0.0, 180.0) - 20015.0).abs() < 5.0);
}

#[test]
fn bounding_boxes() {
    let berlin = BoundingBox::around(52.52, 13.40, 100.0);

    assert!(!berlin.wraps());
    assert!(berlin.min_lat < 51.7 && berlin.max_lat > 53.3);
    assert!(berlin.min_lon < 12.0 && berlin.max_lon > 14.8);

    let fiji = BoundingBox::around(-16.85, 179.9, 100.0);

    assert!(fiji.wraps());
    assert!(fiji.min_lon > 178.0 && fiji.max_lon < -178.0);

    let pole = BoundingBox::around(89.9, 10.0, 100.0);

    assert_eq!((pole.min_lon, pole.max_lon), (-180.0, 180.0));
    assert_eq!(pole.max_lat, 90.0);
    assert!(!pole.wraps());
    assert_eq!(BoundingBox::around(0.0, 0.0, 0.0).min_lat, 0.0);
}
