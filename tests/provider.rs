//! The service provider: config section, singletons, boot checks and the formatter helper.
#![cfg(feature = "laravel")]

mod common;

use laravel_postcodes::{PostcodeError, PostcodeFormatter, PostcodesConfig};

#[tokio::test]
async fn the_config_section_has_defaults() {
    let app = common::configure().create();
    let config = app.config().section::<PostcodesConfig>();

    assert_eq!(config.default_country, None);
    assert_eq!(config.geonames_url, "https://download.geonames.org/export/zip");
    assert_eq!(config.batch_size, 500);
    assert_eq!(config.max_download_bytes, 100_000_000);
    assert_eq!(config.max_unpacked_bytes, 500_000_000);
}

#[tokio::test]
async fn the_config_section_reads_the_environment() {
    let app = common::configure()
        .with_envs([
            ("POSTCODES_DEFAULT_COUNTRY", "nl"),
            ("POSTCODES_GEONAMES_URL", "http://mirror.test/zip"),
            ("POSTCODES_TIMEOUT", "30"),
            ("POSTCODES_CONNECT_TIMEOUT", "3"),
            ("POSTCODES_BATCH_SIZE", "100"),
            ("POSTCODES_MAX_DOWNLOAD_BYTES", "1000"),
            ("POSTCODES_MAX_UNPACKED_BYTES", "2000"),
        ])
        .create();
    let config = app.config().section::<PostcodesConfig>();

    assert_eq!(config.default_country.as_deref(), Some("nl"));
    assert_eq!(config.geonames_url, "http://mirror.test/zip");
    assert_eq!(config.batch_size, 100);
    assert_eq!(config.max_download_bytes, 1000);
    assert_eq!(config.max_unpacked_bytes, 2000);
}

#[tokio::test]
async fn the_formatter_is_a_singleton_with_the_default_country() {
    let app = common::configure()
        .with_env("POSTCODES_DEFAULT_COUNTRY", " nl ")
        .create();
    let first = app.resolve::<PostcodeFormatter>().await;
    let second = app.resolve::<PostcodeFormatter>().await;

    assert!(std::ptr::eq(&*first, &*second));
    assert_eq!(first.default_country(), Some("NL"));
    assert_eq!(first.format_default("1234ab").unwrap(), "1234 AB");
}

#[tokio::test]
async fn booting_checks_the_default_country() {
    common::configure()
        .with_env("POSTCODES_DEFAULT_COUNTRY", "DE")
        .create()
        .boot()
        .await
        .expect("a known country boots");
    common::configure()
        .create()
        .boot()
        .await
        .expect("no default country boots");

    let error = common::configure()
        .with_env("POSTCODES_DEFAULT_COUNTRY", "XX")
        .create()
        .boot()
        .await
        .expect_err("an unknown country does not boot")
        .to_string();

    assert!(error.contains("POSTCODES_DEFAULT_COUNTRY"), "{error}");
    assert!(error.contains("[XX]"), "{error}");
}

#[test]
fn the_formatter_formats_for_display() {
    let formatter = PostcodeFormatter::new();

    assert_eq!(formatter.default_country(), None);
    assert_eq!(formatter.format("GB", "sw1a1aa").unwrap(), "SW1A 1AA");
    assert_eq!(formatter.format("JP", "1000001").unwrap(), "100-0001");
    assert_eq!(
        formatter.format("DE", "oops"),
        Err(PostcodeError::Invalid {
            country: "DE".to_owned(),
            code: "oops".to_owned()
        })
    );
    assert_eq!(
        formatter.format_default("10115"),
        Err(PostcodeError::UnknownCountry(String::new()))
    );
    // Display helpers never fail.
    assert_eq!(formatter.format_or_original("NL", "1234ab"), "1234 AB");
    assert_eq!(formatter.format_or_original("NL", "  old   value "), "OLD VALUE");
    assert_eq!(formatter.format_or_original("XX", "abc"), "ABC");
    assert!(formatter.is_valid("US", "90210"));
    assert_eq!(formatter.example("US"), Some("95014"));
    assert_eq!(
        PostcodeFormatter::new().with_default_country("de").default_country(),
        Some("DE")
    );
}

#[cfg(feature = "lookup")]
#[tokio::test]
async fn the_lookup_pieces_are_registered() {
    use laravel::testing::prelude::*;
    use laravel_postcodes::lookup::PostcodeLookup;

    let app = common::configure().create();

    for command in ["postcodes:install", "postcodes:status"] {
        app.command(&format!("{command} --help")).await.assert_successful();
    }

    let first = app.resolve::<PostcodeLookup>().await;
    let second = app.resolve::<PostcodeLookup>().await;

    assert!(std::ptr::eq(&*first, &*second));
}
