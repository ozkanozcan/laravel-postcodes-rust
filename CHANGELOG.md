# Changelog

## [0.5.1] - 2026-12-25

### Changed

- Accept Laravel Rust 0.5 as well as 0.4 (`laravel-rust = ">=0.4, <0.6"`). No code changes; the package builds
  and its tests pass on 0.5.

## [0.5.0] - 2026-12-18

### Changed

- Requires Laravel Rust 0.4 (`laravel-rust = "0.4"`). Laravel Rust 0.4 made `InputValue` an opaque type, so the
  `PostalCode` rule now reads the submitted value through `as_str()` and `as_number()`, and `one_of` takes an array
  in `#[validate]` attributes (the README, the rule documentation and the `app` example use `one_of(["DE", "NL"])`).
  The public API of this package is unchanged. Applications on Laravel Rust 0.3 stay on the previous release of this
  package.

## [0.4.0] - 2026-12-09

### Changed

- Requires Laravel Rust 0.3 (`laravel-rust = "0.3"`), which replaced sqlx with its own database drivers. The
  integration uses the renamed `laravel::db` types (`Transaction`, `Connection`, `Row`). Applications on Laravel
  Rust 0.2 or older stay on the previous release of this package.

## [0.3.1] - 2026-12-05

Version 0.3.0 was tagged but never published to crates.io: it did not build without the `lookup` feature.

### Changed

- **Breaking:** the `laravel` feature now requires Laravel Rust 0.2 (`laravel-rust = "0.2"`). Laravel Rust
  0.2 changed how embedded migrations are declared, so this release no longer builds against 0.1. Applications
  on Laravel Rust 0.1 stay on the previous release. The framework-independent core is unchanged.

## [0.2.0] - 2026-12-02

### Changed

- The `lookup` feature no longer forces the SQLite backend. **Breaking for `lookup` users who relied on it:** add one of the new features `sqlite`, `postgres` or `mysql` next to `lookup` (or enable a backend on `laravel-rust` yourself), because `laravel-rust` 0.1.4 does not compile its `database` feature without a backend. `database-postgres` and `database-mysql` stay as aliases. The crate's tests keep using the in-memory SQLite through a dev-dependency. This release should be versioned 0.2.0.

## 0.1.0 - 2026-12-02

First release. Beta: Laravel Rust is pre-1.0.

- Postal code rules for 252 countries and territories (185 with postal codes): pattern, examples, canonical format.
  Built from Google's address metadata and GeoNames, CC BY 4.0, with hand corrections (`data/SOURCES.md`, `NOTICE`).
- `is_valid`, `format`, `country`, `countries`, `example`; formatting such as `sw1a1aa` to `SW1A 1AA`, `1234ab` to
  `1234 AB`, `00950` to `00-950`, `01310100` to `01310-100`, `1000001` to `100-0001`. Countries without postal codes
  are listed and report that.
- `laravel` feature: `postcodes` config section, `PostcodesServiceProvider`, validation rule `PostalCode`
  (`for_country`, `for_countries`, `from_field`) and `PostcodeFormatter`.
- `lookup` feature: `postcodes:install --country=DE,FR,US` (streaming GeoNames import, upsert, file date per country),
  `postcodes:status`, `PostcodeLookup` (find, search places and postal codes by prefix, nearby by distance).
  `GB_full` and other full files are never downloaded.
