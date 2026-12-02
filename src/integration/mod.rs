//! The Laravel Rust integration, behind the `laravel` feature.
//!
//! Everything that touches the framework's API lives in this module so beta changes stay local. The core
//! ([`crate::country`], [`crate::format`], [`crate::is_valid`]) never depends on it. The database lookup is a
//! separate feature, see [`crate::lookup`].

mod config;
mod formatter;
mod provider;
mod rule;

pub use config::PostcodesConfig;
pub use formatter::PostcodeFormatter;
pub use provider::PostcodesServiceProvider;
pub use rule::PostalCode;
