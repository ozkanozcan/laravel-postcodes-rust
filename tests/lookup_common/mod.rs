#![allow(dead_code)]

use std::io::Write;

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::testing::prelude::*;
use laravel_postcodes::PostcodesServiceProvider;
use wiremock::MockServer;
use zip::write::SimpleFileOptions;

/// A tiny GeoNames German file: header-less, tab separated, 12 fields.
pub const DE: &str = "\
DE\t10115\tBerlin\tBerlin\tBE\t\t00\tBerlin, Stadt\t11000000\t52.5323\t13.3846\t4
DE\t10117\tBerlin\tBerlin\tBE\t\t00\tBerlin, Stadt\t11000000\t52.5170\t13.3888\t4
DE\t10117\tBerlin Mitte\tBerlin\tBE\t\t00\tBerlin, Stadt\t11000000\t52.5200\t13.4000\t4
DE\t80331\tMünchen\tBayern\tBY\tOberbayern\t091\tMünchen, Landeshauptstadt\t09162000\t48.1372\t11.5755\t4
DE\t80333\tMünchen\tBayern\tBY\tOberbayern\t091\tMünchen, Landeshauptstadt\t09162000\t48.1451\t11.5679\t4
DE\t20095\tHamburg\tHamburg\tHH\t\t00\tHamburg, Freie und Hansestadt\t02000000\t53.5503\t10.0006\t4
DE\t50667\tKöln\tNordrhein-Westfalen\tNW\tRegierungsbezirk Köln\t053\tKöln, Kreisfreie Stadt\t05315000\t50.9381\t6.9598\t4
DE\t01067\tDresden\tSachsen\tSN\tDresden\t146\t\t\t51.0599\t13.7255\t
DE\t10115\tBerlin\tBerlin\tBE\t\t00\tBerlin, Stadt\t11000000\t52.5324\t13.3847\t4
";

/// Lines a hostile or damaged file may hold. None of them may end up in the table.
pub const DE_NOISE: &str = "\
not a row at all
DE\t\tNoCode\t\t\t\t\t\t\t50.0\t8.0\t1
DE\t99999\tOutOfRange\t\t\t\t\t\t\t95.0\t8.0\t1
DE\t99998\tNotANumber\t\t\t\t\t\t\tabc\t8.0\t1
FR\t75008\tParis\tÎle-de-France\t11\tParis\t75\tParis\t751\t48.87\t2.31\t5
";

pub const GB: &str = "\
GB\tSW1A\tLondon\tEngland\tENG\tGreater London\tGLA\t\t\t51.5014\t-0.1419\t4
GB\tM1\tManchester\tEngland\tENG\tGreater Manchester\tGTM\t\t\t53.4794\t-2.2453\t4
";

/// A zip archive with the country file and a readme, like the ones GeoNames serves.
pub fn archive(entries: &[(&str, &str)]) -> Vec<u8> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));

    for (name, contents) in entries {
        writer
            .start_file(*name, SimpleFileOptions::default())
            .expect("a zip entry");
        writer.write_all(contents.as_bytes()).expect("zip contents");
    }

    writer.finish().expect("a finished zip").into_inner()
}

pub fn de_archive() -> Vec<u8> {
    archive(&[
        ("readme.txt", "Readme for GeoNames Postal Code files"),
        ("DE.txt", &format!("{DE}{DE_NOISE}")),
    ])
}

/// The application with the provider, an in-memory SQLite database and the GeoNames URL pointing at `server`.
pub fn configure(server: &MockServer) -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(PostcodesServiceProvider);
        })
        .with_env("POSTCODES_GEONAMES_URL", server.uri())
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
}

/// A migrated application.
pub async fn app(server: &MockServer) -> Application {
    let app = configure(server).create();

    app.command("migrate").await.assert_successful();

    app
}
