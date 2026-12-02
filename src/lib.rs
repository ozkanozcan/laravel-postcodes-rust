//! Postal code validation, formatting and an optional GeoNames lookup for
//! [Laravel Rust](https://laravel.com/rust). The counterpart of the PHP packages `axlon/laravel-postal-code-validation`
//! and `brick/postcode`.
//!
//! The crate has three layers:
//!
//! - The **core** ([`country`], [`is_valid`], [`format`], [`Country`], [`geonames`]) does not depend on any framework
//!   and compiles with `--no-default-features`. It knows the postal code format of every country that has one:
//!   a pattern, examples, and the canonical way to write a code. Countries without postal codes are listed too.
//! - The **`laravel` feature** (on by default) adds the integration in [`integration`]: the `postcodes` config
//!   section, the [`PostcodesServiceProvider`], the validation rule [`PostalCode`] and the [`PostcodeFormatter`].
//! - The **`lookup` feature** adds a database of places: `postcodes:install --country=DE,FR,US` downloads a country
//!   file from GeoNames into your database, and [`PostcodeLookup`](lookup::PostcodeLookup) finds places by postal
//!   code, searches them by prefix and lists the nearby postal codes.
//!
//! ```
//! use laravel_postcodes::{country, format, is_valid};
//!
//! assert_eq!(format("GB", "sw1a1aa").unwrap(), "SW1A 1AA");
//! assert_eq!(format("NL", "1234ab").unwrap(), "1234 AB");
//! assert_eq!(format("PL", "00950").unwrap(), "00-950");
//! assert!(is_valid("JP", "1000001"));
//! assert!(!country("HK").unwrap().has_postal_codes());
//! ```
//!
//! The rules are built from Google's address metadata (libaddressinput) and GeoNames data, both CC BY 4.0. See the
//! `NOTICE` file and `data/SOURCES.md`.

mod error;
pub mod geonames;
mod rules;
mod template;

#[cfg(feature = "laravel")]
pub mod integration;
#[cfg(feature = "lookup")]
pub mod lookup;

pub use error::{PostcodeError, Result};
pub use rules::{Country, countries, country, example, format, has_postal_codes, is_valid};

#[cfg(feature = "laravel")]
pub use integration::{PostalCode, PostcodeFormatter, PostcodesConfig, PostcodesServiceProvider};
