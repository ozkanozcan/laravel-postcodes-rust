# laravel-postcodes

> Part of **OzSuite**, open-source packages for Laravel Rust by Özkan Özcan. A community package, not an official Laravel package. See [all OzSuite packages](https://github.com/ozkanozcan/laravel-rust-packages).

Postal code validation and formatting for every country, plus an optional GeoNames lookup, for
[Laravel Rust](https://laravel.com/rust). This crate is the Rust counterpart of the PHP packages
`axlon/laravel-postal-code-validation` (validation rule) and `brick/postcode` (formatting).

> **Beta.** Laravel Rust is pre-1.0 and its API still changes. This crate follows it closely and may need updates
> between framework releases.

- Format rules for 252 countries and territories: a pattern, examples and the canonical way to write a code. Countries
  without postal codes (Hong Kong, Qatar, the United Arab Emirates...) are listed and say so.
- Normalization: `sw1a1aa` becomes `SW1A 1AA`, `1234ab` becomes `1234 AB`, `00950` becomes `00-950`, `01310100`
  becomes `01310-100`, `1000001` becomes `100-0001`, `902101234` becomes `90210-1234`.
- A validation rule: `PostalCode::for_country("DE")`, several countries, or the country from another request field.
- Optional lookup in your own database: `postcodes:install --country=DE,FR,US` downloads GeoNames data. Find a place
  by postal code, search places by prefix, list the nearby postal codes.

## Installation

```shell
cargo add laravel-postcodes
```

Register the provider in `src/app.rs`:

```rust
Application::configure().with_providers(|providers| {
    providers.add(laravel_postcodes::PostcodesServiceProvider);
})
```

The provider registers the `postcodes` config section and the `PostcodeFormatter` singleton. Validation and
formatting need no configuration and no database.

## Configuration

Environment variables (all optional):

| Variable | Default | Meaning |
| --- | --- | --- |
| `POSTCODES_DEFAULT_COUNTRY` | none | Country the `PostcodeFormatter` assumes in `format_default`. Booting fails for an unknown code. |
| `POSTCODES_GEONAMES_URL` | `https://download.geonames.org/export/zip` | Download directory; files are `{url}/{CC}.zip`. For a mirror or tests. |
| `POSTCODES_TIMEOUT` | `300` | Seconds a download may take. |
| `POSTCODES_CONNECT_TIMEOUT` | `15` | Seconds to wait for the connection. |
| `POSTCODES_BATCH_SIZE` | `500` | Rows per upsert statement. |
| `POSTCODES_MAX_DOWNLOAD_BYTES` | `100000000` | Largest download. |
| `POSTCODES_MAX_UNPACKED_BYTES` | `500000000` | Largest unpacked file, a zip bomb guard. |

## Validation

```rust
use laravel::prelude::*;
use laravel_postcodes::PostalCode;

#[laravel::input]
#[validate(anyone)]
pub struct Address {
    #[validate(required, one_of(["DE", "NL", "BE"]))]
    country: String,
    // The country comes from another field of the request...
    #[validate(required, PostalCode::from_field("country"))]
    postal_code: String,
    // ...or is fixed, or one of several.
    #[validate(PostalCode::for_country("DE"))]
    german_postal_code: Option<String>,
    #[validate(PostalCode::for_countries(["NL", "BE", "LU"]))]
    benelux_postal_code: Option<String>,
}
```

Like the framework's other rules it skips missing and blank values, so add `required`. Case, spaces and hyphens do not
matter. The rule rejects a value for an unknown country, for a country without postal codes, and when the field that
names the country is missing. The message is `The :attribute must be a valid postal code for :country.`; replace it
with `.message("...")`, the placeholder `:country` holds the country name.

The rule only validates. Store the canonical form with `laravel_postcodes::format(&country, &code)`.

## Formatting and rules without the framework

The core compiles with `--no-default-features` and has no framework dependency.

```rust
use laravel_postcodes::{country, example, format, is_valid};

assert_eq!(format("GB", "sw1a1aa")?, "SW1A 1AA");
assert_eq!(format("NL", "1234ab")?, "1234 AB");
assert_eq!(format("LV", "1050")?, "LV-1050");
assert_eq!(format("SE", "SE-111 22")?, "111 22");
assert!(is_valid("JP", "1000001"));
assert!(!is_valid("DE", "1011"));
assert!(!country("HK").unwrap().has_postal_codes());
assert_eq!(example("US"), Some("95014"));
```

`format` ignores spaces, dots and hyphens in the input, drops the country's own code in front of the value (`DK-2100`),
and fails with `PostcodeError::Invalid`, `NoPostalCodes` or `UnknownCountry`. `country("NL")` returns the rules: `iso()`,
`name()`, `pattern()`, `examples()`, `source()`. In the framework, `PostcodeFormatter` (resolved from the container)
adds `format_or_original` for display values that must never fail.

Patterns check the shape of a code, not that it is assigned. Where the sources disagreed or were wrong, the table was
corrected by hand; see `data/SOURCES.md`.

## Lookup (feature `lookup`)

```toml
laravel-postcodes = { version = "0.1", features = ["lookup", "sqlite"] }
```

The lookup needs a database backend: add `sqlite`, `postgres` or `mysql` next to `lookup` (the framework needs one to
compile). Create the tables and install countries:

```shell
laravel migrate
laravel postcodes:install --country=DE,FR,US
laravel postcodes:status
```

`postcodes:install` downloads `{CC}.zip` from <https://download.geonames.org/export/zip/> into a temp file, reads
`{CC}.txt` as a stream, and upserts the rows (postal code, place name, three levels of admin names and codes,
latitude, longitude, accuracy) in one transaction, so a failed download or a damaged file changes nothing. The date of
the file (its `Last-Modified`) is recorded per country in `postcode_imports`. `--replace` deletes the country's rows
first, so postal codes that GeoNames dropped disappear.

```rust
let lookup = laravel::resolve::<PostcodeLookup>().await?;

let places = lookup.find("DE", "10115").await?;               // place, region, coordinates
let by_name = lookup.search_places(Some("DE"), "mun", 10).await?;       // place name prefix
let by_code = lookup.search_postal_codes(Some("DE"), "101", 10).await?; // postal code prefix
let near = lookup.nearby(52.52, 13.40, 25.0, 10, Some("DE")).await?;    // nearest first, with distance_km
let around = lookup.nearby_postal_code("DE", "10115", 25.0, 10).await?;
```

`nearby` narrows the rows with a bounding box in SQL and computes the haversine distance in Rust; it handles the
antimeridian and the poles.

**United Kingdom.** Only `GB.zip` is downloaded: the outward codes (`SW1A`, `M1`). The full UK file contains Royal Mail
data under a separate copyright (the GeoNames readme says so), so `GB_full.csv.zip` is never downloaded or read.
Canada and the Netherlands are first parts only in the plain GeoNames file as well, Ireland and Malta only the first
letters. `find` therefore falls back from `SW1A 1AA` to `SW1A`, from `1011 AB` to `1011`, and from `90210-1234` to
`90210`.

The downloaded files are untrusted data: the size of the download and of the unpacked file is limited, only the entry
`{CC}.txt` is read, every row is checked, and nothing is executed.

## Feature flags

| Feature | Default | Adds |
| --- | --- | --- |
| `laravel` | yes | Config section, provider, `PostalCode` rule, `PostcodeFormatter`. |
| `lookup` | no | Tables, `postcodes:install`, `postcodes:status`, `PostcodeLookup`, the GeoNames download. Enables `laravel-rust/database` but no backend. |
| `sqlite` | no | `lookup` on the SQLite backend of `laravel-rust`. |
| `postgres` | no | `lookup` on the PostgreSQL backend. |
| `mysql` | no | `lookup` on the MySQL backend. |

`laravel-rust` 0.1.4 does not compile its `database` feature without a backend, so use `lookup` together with one of
`sqlite`, `postgres`, `mysql` (or a backend you enable on `laravel-rust` yourself):

```toml
laravel-postcodes = { version = "0.1", features = ["postgres"] }
```

(`database-postgres` and `database-mysql` still work as aliases.)

## Testing

```shell
cargo test
cargo test --no-default-features
cargo test --features lookup,sqlite
```

Tests never touch the network: the GeoNames import runs against a `wiremock` server serving a small zip file, into an
in-memory SQLite database. `PostalCode` is tested through the framework's test client. In your own tests, point
`POSTCODES_GEONAMES_URL` at a mock server the same way.

## Data and attribution

The format rules are derived from Google's address metadata (libaddressinput, CC BY 4.0) and GeoNames (CC BY 4.0). The
lookup data is GeoNames postal code data, CC BY 4.0, downloaded at runtime: if your application shows it, give credit to
[GeoNames](https://www.geonames.org). See the `NOTICE` file and `data/SOURCES.md`.

## OzSuite packages

OzSuite is a family of open-source packages for Laravel Rust, maintained by Özkan Özcan. The full, up-to-date list lives at [ozkanozcan/laravel-rust-packages](https://github.com/ozkanozcan/laravel-rust-packages).

## Support and custom work

This package is built and maintained by [Özkan Özcan](https://ozkanozcan.com). See it running in the
[live demo](https://rustdemo.ozkanozcan.com).

Need a fix sooner, a custom feature, a port of another Laravel package, or a project moved to Laravel Rust?
[Hire me](https://ozkanozcan.com/laravel-rust/?utm_source=github&utm_medium=readme&utm_campaign=laravel-postcodes-rust): I reply within one working day.

## License

MIT. See `LICENSE`. The bundled and downloaded data carries its own license, see `NOTICE`.
