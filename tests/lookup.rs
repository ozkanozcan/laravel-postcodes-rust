//! Finding, searching and the nearby query, on SQLite.
#![cfg(feature = "lookup")]

mod lookup_common;

use laravel::testing::prelude::*;
use laravel_postcodes::lookup::PostcodeLookup;
use lookup_common::{GB, app, archive, de_archive};
use wiremock::matchers::{method, path};
use wiremock::{Mock, MockServer, ResponseTemplate};

async fn installed() -> (MockServer, laravel::Application) {
    let server = MockServer::start().await;
    let app = app(&server).await;

    for (file, body) in [
        ("DE.zip", de_archive()),
        ("GB.zip", archive(&[("GB.txt", GB)])),
        (
            "NL.zip",
            archive(&[(
                "NL.txt",
                "NL\t1011\tAmsterdam\tNoord-Holland\t07\tGemeente Amsterdam\t0363\t\t\t52.3702\t4.8952\t4\n",
            )]),
        ),
        (
            "US.zip",
            archive(&[(
                "US.txt",
                "US\t90210\tBeverly Hills\tCalifornia\tCA\tLos Angeles\t037\t\t\t34.0901\t-118.4065\t4\n\
                 US\t10001\tNew York\tNew York\tNY\tNew York\t061\t\t\t40.7484\t-73.9967\t4\n",
            )]),
        ),
        (
            "FJ.zip",
            archive(&[(
                "FJ.txt",
                "FJ\t0001\tSuva\t\t\t\t\t\t\t-18.14\t178.44\t1\nFJ\t0002\tNausori\t\t\t\t\t\t\t-18.02\t178.54\t1\n\
                 FJ\t0003\tTaveuni\t\t\t\t\t\t\t-16.85\t-179.98\t1\n",
            )]),
        ),
    ] {
        Mock::given(method("GET"))
            .and(path(format!("/{file}")))
            .respond_with(ResponseTemplate::new(200).set_body_bytes(body))
            .mount(&server)
            .await;
    }

    app.command("postcodes:install --country=DE,GB,NL,US,FJ")
        .await
        .assert_successful();

    (server, app)
}

#[tokio::test]
async fn finds_places_by_postal_code() {
    let (_server, app) = installed().await;
    let lookup = app.resolve::<PostcodeLookup>().await;
    let found = app
        .scope(async || Ok::<_, laravel::Error>(lookup.find("DE", "10117").await?))
        .await
        .unwrap();

    assert_eq!(found.len(), 2);
    assert_eq!(found[0].place_name, "Berlin");
    assert_eq!(found[1].place_name, "Berlin Mitte");
    assert_eq!(found[0].admin1_name.as_deref(), Some("Berlin"));
    assert_eq!(found[0].admin1_code.as_deref(), Some("BE"));
    assert!((found[0].latitude - 52.5170).abs() < 1e-9);
    assert!((found[0].longitude - 13.3888).abs() < 1e-9);
    assert_eq!(found[0].accuracy, Some(4));

    let munich = app
        .scope(async || Ok::<_, laravel::Error>(lookup.find("de", " 80331 ").await?))
        .await
        .unwrap();

    assert_eq!(munich[0].place_name, "München");
    assert_eq!(munich[0].admin2_name.as_deref(), Some("Oberbayern"));
    assert_eq!(munich[0].admin3_name.as_deref(), Some("München, Landeshauptstadt"));

    let dresden = app
        .scope(async || Ok::<_, laravel::Error>(lookup.find("DE", "01067").await?))
        .await
        .unwrap();

    assert_eq!(dresden[0].admin3_name, None);
    assert_eq!(dresden[0].accuracy, None);

    let none = app
        .scope(async || Ok::<_, laravel::Error>((lookup.find("DE", "99999").await?, lookup.find("FR", "75008").await?)))
        .await
        .unwrap();

    assert!(none.0.is_empty() && none.1.is_empty());
}

#[tokio::test]
async fn a_full_code_finds_the_first_part_for_gb_nl_and_us() {
    let (_server, app) = installed().await;
    let lookup = app.resolve::<PostcodeLookup>().await;
    let (gb, nl, us, exact) = app
        .scope(async || {
            Ok::<_, laravel::Error>((
                lookup.find("GB", "sw1a1aa").await?,
                lookup.find("nl", "1011 ab").await?,
                lookup.find("US", "90210-1234").await?,
                lookup.find_exact("GB", "sw1a 1aa").await?,
            ))
        })
        .await
        .unwrap();

    assert_eq!(gb[0].place_name, "London");
    assert_eq!(gb[0].postal_code, "SW1A");
    assert_eq!(nl[0].place_name, "Amsterdam");
    assert_eq!(us[0].place_name, "Beverly Hills");
    assert!(exact.is_empty(), "find_exact does not guess");
}

#[tokio::test]
async fn searches_places_and_postal_codes_by_prefix() {
    let (_server, app) = installed().await;
    let lookup = app.resolve::<PostcodeLookup>().await;
    let (places, in_country, none, percent, codes, codes_all) = app
        .scope(async || {
            Ok::<_, laravel::Error>((
                lookup.search_places(None, "ber", 10).await?,
                lookup.search_places(Some("us"), "new", 10).await?,
                lookup.search_places(None, "", 10).await?,
                lookup.search_places(None, "%", 10).await?,
                lookup.search_postal_codes(Some("DE"), "10", 10).await?,
                lookup.search_postal_codes(None, "10", 1).await?,
            ))
        })
        .await
        .unwrap();

    let names: Vec<&str> = places.iter().map(|place| place.place_name.as_str()).collect();

    assert_eq!(
        names,
        ["Berlin", "Berlin", "Berlin Mitte", "Beverly Hills"]
            .iter()
            .take(3)
            .copied()
            .collect::<Vec<_>>()
    );
    assert_eq!(in_country.len(), 1);
    assert_eq!(in_country[0].postal_code, "10001");
    assert!(none.is_empty());
    assert!(percent.is_empty(), "% is matched literally");
    assert_eq!(
        codes.iter().map(|code| code.postal_code.as_str()).collect::<Vec<_>>(),
        ["10115", "10117", "10117"]
    );
    assert_eq!(codes_all.len(), 1);
}

#[tokio::test]
async fn lists_nearby_postal_codes_by_distance() {
    let (_server, app) = installed().await;
    let lookup = app.resolve::<PostcodeLookup>().await;
    // From Berlin Mitte (10117), the other Berlin codes are a few kilometres away, Hamburg is about 255 km.
    let (near, wide, limited, other_country, from_code) = app
        .scope(async || {
            Ok::<_, laravel::Error>((
                lookup.nearby(52.5200, 13.4000, 10.0, 10, None).await?,
                lookup.nearby(52.5200, 13.4000, 300.0, 10, Some("DE")).await?,
                lookup.nearby(52.5200, 13.4000, 300.0, 2, None).await?,
                lookup.nearby(52.5200, 13.4000, 300.0, 10, Some("GB")).await?,
                lookup.nearby_postal_code("DE", "20095", 600.0, 10).await?,
            ))
        })
        .await
        .unwrap();

    assert_eq!(near.len(), 3);
    assert_eq!(near[0].postcode.place_name, "Berlin Mitte");
    assert!(near[0].distance_km < 0.001);
    assert!(near[0].distance_km <= near[1].distance_km && near[1].distance_km <= near[2].distance_km);
    assert!(near.iter().all(|n| n.distance_km <= 10.0));

    // Hamburg to Berlin is about 255 km and Dresden about 164 km, München about 504 km.
    let names: Vec<(&str, u32)> = wide
        .iter()
        .map(|n| (n.postcode.place_name.as_str(), n.distance_km.round() as u32))
        .collect();

    assert!(names.contains(&("Dresden", 164)), "{names:?}");
    assert!(names.contains(&("Hamburg", 255)), "{names:?}");
    assert!(!names.iter().any(|(name, _)| *name == "München"));
    assert_eq!(limited.len(), 2);
    assert!(other_country.is_empty());

    assert!(from_code.iter().all(|n| n.postcode.postal_code != "20095"));
    assert!(from_code.iter().any(|n| n.postcode.place_name == "Berlin"));
}

#[tokio::test]
async fn nearby_handles_the_antimeridian_and_bad_input() {
    let (_server, app) = installed().await;
    let lookup = app.resolve::<PostcodeLookup>().await;
    // Taveuni sits at -179.98, Suva at 178.44: about 190 km apart across the 180th meridian.
    let across = app
        .scope(async || Ok::<_, laravel::Error>(lookup.nearby(-16.85, 179.9, 100.0, 10, Some("FJ")).await?))
        .await
        .unwrap();

    assert_eq!(across.len(), 1);
    assert_eq!(across[0].postcode.place_name, "Taveuni");

    let (latitude, longitude, radius, nan) = app
        .scope(async || {
            Ok::<_, laravel::Error>((
                lookup.nearby(91.0, 0.0, 1.0, 1, None).await.is_err(),
                lookup.nearby(0.0, 181.0, 1.0, 1, None).await.is_err(),
                lookup.nearby(0.0, 0.0, -1.0, 1, None).await.is_err(),
                lookup.nearby(0.0, 0.0, f64::NAN, 1, None).await.is_err(),
            ))
        })
        .await
        .unwrap();

    assert!(latitude && longitude && radius && nan);
}

#[tokio::test]
async fn reports_what_is_installed() {
    let (_server, app) = installed().await;
    let lookup = app.resolve::<PostcodeLookup>().await;
    let (status, yes, no, invalid) = app
        .scope(async || {
            Ok::<_, laravel::Error>((
                lookup.status().await?,
                lookup.is_installed("DE").await?,
                lookup.is_installed("FR").await?,
                lookup.is_installed("nope").await.is_err(),
            ))
        })
        .await
        .unwrap();

    assert_eq!(
        status
            .iter()
            .map(|import| import.country_code.as_str())
            .collect::<Vec<_>>(),
        ["DE", "FJ", "GB", "NL", "US"]
    );
    assert!(yes && !no && invalid);
}
