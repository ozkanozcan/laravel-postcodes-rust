//! Install a country from a GeoNames file and look postal codes up, in an in-memory SQLite database.
//!
//! ```shell
//! cargo run --example lookup --features lookup,sqlite
//! ```
//!
//! This example serves a tiny file from a local server so it needs no network. In a real application run
//! `laravel postcodes:install --country=DE,FR,US` instead; it downloads from GeoNames (CC BY 4.0).

use std::io::{Read, Write};
use std::net::TcpListener;

use laravel::Application;
use laravel::config::database::ConnectionConfig;
use laravel::testing::prelude::*;
use laravel_postcodes::PostcodesServiceProvider;
use laravel_postcodes::lookup::PostcodeLookup;
use zip::write::SimpleFileOptions;

const DE: &str = "DE\t10115\tBerlin\tBerlin\tBE\t\t00\tBerlin, Stadt\t11000000\t52.5323\t13.3846\t4\n\
                  DE\t80331\tMunchen\tBayern\tBY\tOberbayern\t091\t\t\t48.1372\t11.5755\t4\n";

/// Serve one zip file for every request, on a random local port.
fn serve_zip() -> std::io::Result<String> {
    let mut writer = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));

    writer.start_file("DE.txt", SimpleFileOptions::default())?;
    writer.write_all(DE.as_bytes())?;

    let body = writer.finish()?.into_inner();
    let listener = TcpListener::bind("127.0.0.1:0")?;
    let url = format!("http://{}", listener.local_addr()?);

    std::thread::spawn(move || {
        for stream in listener.incoming().flatten() {
            let mut stream = stream;
            let mut request = [0_u8; 2048];
            let _ = stream.read(&mut request);
            let head = format!(
                "HTTP/1.1 200 OK\r\nContent-Type: application/zip\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        }
    });

    Ok(url)
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel::Result<()> {
    let url = serve_zip().map_err(|error| laravel::Error::msg(error.to_string()))?;
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(PostcodesServiceProvider);
        })
        .with_env("POSTCODES_GEONAMES_URL", url)
        .with_config(|config, _| {
            let mut connection = ConnectionConfig::new("sqlite::memory:");
            connection.max_connections = 1;
            config.database.default = "app".into();
            config.database.add_connection("app", connection);
        })
        .create();

    // `laravel migrate` and `laravel postcodes:install --country=DE` in a real application.
    app.command("migrate --force").await.assert_successful();
    app.command("postcodes:install --country=DE").await.assert_successful();

    let lookup = app.resolve::<PostcodeLookup>().await;

    app.scope(async || {
        for place in lookup.find("DE", "10115").await? {
            println!(
                "{} {} ({}), {:.4} {:.4}",
                place.postal_code,
                place.place_name,
                place.admin1_name.as_deref().unwrap_or("-"),
                place.latitude,
                place.longitude
            );
        }

        for place in lookup.search_places(Some("DE"), "mun", 5).await? {
            println!("{} -> {}", place.place_name, place.postal_code);
        }

        for nearby in lookup.nearby(52.52, 13.40, 5.0, 5, Some("DE")).await? {
            println!("{:.1} km: {}", nearby.distance_km, nearby.postcode.postal_code);
        }

        Ok(())
    })
    .await
}
