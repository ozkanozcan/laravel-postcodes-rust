# Changelog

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
