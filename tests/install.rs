//! `postcodes:install`: a GeoNames file from a mock server into an in-memory SQLite database.
#![cfg(feature = "lookup")]

mod lookup_common;

use laravel::testing::prelude::*;
use laravel_postcodes::lookup::{ImportError, Postcode, PostcodeImport, PostcodeLookup};
use lookup_common::{GB, app, archive, de_archive};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn serve(server: &MockServer, file: &str, body: Vec<u8>, last_modified: Option<&str>) {
    let mut response = ResponseTemplate::new(200).set_body_bytes(body);

    if let Some(date) = last_modified {
        response = response.insert_header("Last-Modified", date);
    }

    Mock::given(method("GET"))
        .and(path(format!("/{file}")))
        .respond_with(response)
        .mount(server)
        .await;
}

#[tokio::test]
async fn installs_a_country_and_records_the_file_date() {
    let server = MockServer::start().await;
    let app = app(&server).await;

    serve(&server, "DE.zip", de_archive(), Some("Mon, 30 Nov 2026 03:04:05 GMT")).await;

    app.command("postcodes:install --country=DE")
        .await
        .assert_successful()
        .assert_error_output_contains("DE: 9 row(s) written, 5 skipped, 8 in the table. File date: 2026-11-30.")
        .assert_output_contains("GeoNames");

    // The nine rows of the file minus the exact duplicate: one row per (postal code, place).
    app.assert_database_count("postcodes", 8).await;
    app.assert_database_has(
        "postcodes",
        json!({ "country_code": "DE", "postal_code": "80331", "place_name": "München", "admin1_name": "Bayern", "admin1_code": "BY", "admin2_name": "Oberbayern", "admin3_code": "09162000" }),
    )
    .await;
    // The invalid lines and the French row are not imported.
    app.assert_database_missing("postcodes", json!({ "postal_code": "99999" }))
        .await;
    app.assert_database_missing("postcodes", json!({ "country_code": "FR" }))
        .await;
    app.assert_database_has(
        "postcode_imports",
        json!({ "country_code": "DE", "source_date": "2026-11-30", "row_count": 8 }),
    )
    .await;
}

#[tokio::test]
async fn a_second_install_updates_rows_and_keeps_the_count() {
    let server = MockServer::start().await;
    let app = app(&server).await;

    serve(&server, "DE.zip", de_archive(), None).await;
    app.command("postcodes:install --country=DE").await.assert_successful();
    app.command("postcodes:install --country=DE")
        .await
        .assert_successful()
        .assert_error_output_contains("8 in the table. File date: unknown.");

    app.assert_database_count("postcodes", 8).await;
    app.assert_database_count("postcode_imports", 1).await;
}

#[tokio::test]
async fn upserts_changed_rows_and_replace_removes_dropped_ones() {
    let server = MockServer::start().await;
    let app = app(&server).await;

    serve(&server, "DE.zip", de_archive(), None).await;
    app.command("postcodes:install --country=DE").await.assert_successful();

    // GeoNames moves Hamburg and drops everything else.
    let newer = archive(&[(
        "DE.txt",
        "DE\t20095\tHamburg\tHamburg\tHH\t\t00\tHamburg\t02000000\t53.0\t10.5\t4\n",
    )]);

    server.reset().await;
    serve(&server, "DE.zip", newer.clone(), None).await;
    app.command("postcodes:install --country=DE").await.assert_successful();

    app.assert_database_count("postcodes", 8).await;
    app.assert_database_has("postcodes", json!({ "postal_code": "20095", "latitude": 53.0 }))
        .await;

    app.command("postcodes:install --country=DE --replace")
        .await
        .assert_successful();

    app.assert_database_count("postcodes", 1).await;
    app.assert_database_has("postcode_imports", json!({ "country_code": "DE", "row_count": 1 }))
        .await;
}

#[tokio::test]
async fn several_countries_and_failures_are_reported_per_country() {
    let server = MockServer::start().await;
    let app = app(&server).await;

    serve(&server, "DE.zip", de_archive(), None).await;
    serve(&server, "GB.zip", archive(&[("GB.txt", GB)]), None).await;
    // FR is not mocked: the server answers 404.

    app.command("postcodes:install --country=DE,gb,FR")
        .await
        .assert_failed()
        .assert_error_output_contains("DE: 9 row(s) written")
        .assert_error_output_contains("GB: 2 row(s) written")
        .assert_error_output_contains("FR: GeoNames has no postal code file for FR")
        .assert_error_output_contains("1 country file(s) could not be installed.");

    app.assert_database_count("postcodes", 10).await;
    app.assert_database_count("postcode_imports", 2).await;
}

#[tokio::test]
async fn only_the_plain_country_file_is_ever_requested() {
    let server = MockServer::start().await;
    let app = app(&server).await;

    serve(&server, "GB.zip", archive(&[("GB.txt", GB)]), None).await;
    // Even when a server offers them, these are never asked for.
    serve(
        &server,
        "GB_full.csv.zip",
        archive(&[("GB_full.txt", "GB\tSW1A 1AA\tX\t\t\t\t\t\t\t0\t0\t1\n")]),
        None,
    )
    .await;
    serve(&server, "allCountries.zip", archive(&[("allCountries.txt", GB)]), None).await;

    for argument in ["GB", "UK", "GB_full", "allCountries", "../etc", "G", "GBR", "ZZ", ""] {
        let _ = app.command(&format!("postcodes:install --country='{argument}'")).await;
    }

    let requests = server.received_requests().await.unwrap_or_default();
    let paths: Vec<String> = requests.iter().map(|request| request.url.path().to_owned()).collect();

    assert!(!paths.is_empty());
    assert!(paths.iter().all(|path| path == "/GB.zip"), "{paths:?}");
    app.assert_database_missing("postcodes", json!({ "postal_code": "SW1A 1AA" }))
        .await;
    app.assert_database_has("postcodes", json!({ "country_code": "GB", "postal_code": "SW1A" }))
        .await;
}

#[tokio::test]
async fn a_damaged_archive_leaves_the_table_unchanged() {
    let server = MockServer::start().await;
    let app = app(&server).await;
    let lookup = app.resolve::<PostcodeLookup>().await;

    serve(&server, "DE.zip", de_archive(), None).await;
    app.command("postcodes:install --country=DE").await.assert_successful();

    for (body, expected) in [
        (b"this is not a zip".to_vec(), "the archive is not usable"),
        (archive(&[("readme.txt", "only a readme")]), "the archive has no DE.txt"),
        (
            archive(&[("DE.txt", "garbage\nmore garbage\n")]),
            "the file has no valid rows",
        ),
    ] {
        server.reset().await;
        serve(&server, "DE.zip", body, None).await;

        let error = app
            .scope(async || Ok::<_, laravel::Error>(lookup.install("DE", true).await))
            .await
            .unwrap()
            .expect_err("the import should fail");

        assert!(error.to_string().contains(expected), "{error}");
        // Even with --replace the old rows are still there: the transaction rolled back.
        app.assert_database_count("postcodes", 8).await;
    }
}

#[tokio::test]
async fn download_limits_and_http_errors() {
    let server = MockServer::start().await;
    let app = common_app_with_limits(&server).await;
    let lookup = app.resolve::<PostcodeLookup>().await;

    serve(&server, "DE.zip", de_archive(), None).await;
    Mock::given(method("GET"))
        .and(path("/AT.zip"))
        .respond_with(ResponseTemplate::new(500))
        .mount(&server)
        .await;

    let too_large = app
        .scope(async || Ok::<_, laravel::Error>(lookup.install("DE", false).await))
        .await
        .unwrap()
        .expect_err("the file is above the limit");
    let status = app
        .scope(async || Ok::<_, laravel::Error>(lookup.install("AT", false).await))
        .await
        .unwrap()
        .expect_err("a server error");
    let unknown = app
        .scope(async || Ok::<_, laravel::Error>(lookup.install("XX", false).await))
        .await
        .unwrap()
        .expect_err("an unknown country");

    assert!(matches!(too_large, ImportError::TooLarge(100)), "{too_large}");
    assert!(matches!(status, ImportError::Status(500)), "{status}");
    assert!(matches!(unknown, ImportError::InvalidCountry(_)), "{unknown}");
    app.assert_database_count("postcodes", 0).await;
}

async fn common_app_with_limits(server: &MockServer) -> laravel::Application {
    let app = lookup_common::configure(server)
        .with_env("POSTCODES_MAX_DOWNLOAD_BYTES", "100")
        .create();

    app.command("migrate").await.assert_successful();

    app
}

#[tokio::test]
async fn the_unpacked_size_is_limited() {
    let server = MockServer::start().await;
    let app = lookup_common::configure(&server)
        .with_env("POSTCODES_MAX_UNPACKED_BYTES", "200")
        .create();

    app.command("migrate").await.assert_successful();
    serve(&server, "DE.zip", de_archive(), None).await;

    let lookup = app.resolve::<PostcodeLookup>().await;
    let error = app
        .scope(async || Ok::<_, laravel::Error>(lookup.install("DE", false).await))
        .await
        .unwrap()
        .expect_err("the unpacked file is above the limit");

    assert!(matches!(error, ImportError::TooLarge(200)), "{error}");
    app.assert_database_count("postcodes", 0).await;
}

#[tokio::test]
async fn status_lists_the_imports() {
    let server = MockServer::start().await;
    let app = app(&server).await;

    app.command("postcodes:status")
        .await
        .assert_successful()
        .assert_error_output_contains("No postal codes installed yet");

    serve(&server, "DE.zip", de_archive(), Some("Mon, 30 Nov 2026 03:04:05 GMT")).await;
    app.command("postcodes:install --country=DE").await.assert_successful();
    app.command("postcodes:status")
        .await
        .assert_successful()
        .assert_output_contains("DE")
        .assert_output_contains("2026-11-30");

    let imports = app
        .scope(async || Ok::<_, laravel::Error>(PostcodeImport::all().await?))
        .await
        .unwrap();
    let rows = app
        .scope(async || Ok::<_, laravel::Error>(Postcode::all().await?))
        .await
        .unwrap();

    assert_eq!(imports.len(), 1);
    assert_eq!(imports[0].row_count, 8);
    assert_eq!(rows.len(), 8);
}

#[tokio::test]
async fn the_install_command_requires_a_country() {
    let server = MockServer::start().await;
    let app = app(&server).await;

    app.command("postcodes:install").await.assert_failed();
}
