//! The bundled rule table: every row is well formed and every example is valid and stable.

use laravel_postcodes::{countries, country, format, is_valid};

#[test]
fn the_table_covers_the_world() {
    let all = countries();

    assert!(all.len() >= 245, "{} countries", all.len());
    assert!(all.iter().filter(|country| country.has_postal_codes()).count() >= 180);
    assert!(
        all.windows(2).all(|pair| pair[0].iso() < pair[1].iso()),
        "sorted and unique"
    );

    for iso in [
        "US", "GB", "DE", "FR", "NL", "BR", "JP", "CA", "AU", "IN", "XK", "AX", "GG", "IM", "JE",
    ] {
        assert!(country(iso).is_some_and(|country| country.has_postal_codes()), "{iso}");
    }
}

#[test]
fn every_pattern_compiles_and_matches_its_examples() {
    for country in countries().iter().filter(|country| country.has_postal_codes()) {
        assert!(!country.examples().is_empty(), "{} has no example", country.iso());

        for example in country.examples() {
            assert!(
                country.is_valid(example),
                "{}: example [{example}] is not valid for {:?}",
                country.iso(),
                country.pattern()
            );
        }
    }
}

#[test]
fn formatting_an_example_is_stable() {
    for country in countries().iter().filter(|country| country.has_postal_codes()) {
        for example in country.examples() {
            let once = country
                .format(example)
                .unwrap_or_else(|error| panic!("{}: {error}", country.iso()));
            let twice = country
                .format(&once)
                .unwrap_or_else(|error| panic!("{}: {error}", country.iso()));

            assert_eq!(once, twice, "{}: [{example}] is not stable", country.iso());
        }
    }
}

#[test]
fn countries_without_postal_codes_reject_everything() {
    for iso in ["HK", "AE", "QA", "IE_", "AO", "BS", "FJ", "ZW", "UG", "PA", "KP", "MO"] {
        let Some(country) = country(iso) else { continue };

        assert!(!country.has_postal_codes(), "{iso}");
        assert!(country.pattern().is_none());
        assert!(!is_valid(iso, "12345"));
        assert!(country.format("12345").is_err());
    }

    assert_eq!(country("HK").unwrap().name(), "Hong Kong");
}

#[test]
fn unknown_countries_and_aliases() {
    assert!(country("XX").is_none());
    assert!(!is_valid("XX", "12345"));
    assert!(format("XX", "12345").is_err());
    assert_eq!(country("uk").unwrap().iso(), "GB");
    assert_eq!(country(" de ").unwrap().iso(), "DE");
}
