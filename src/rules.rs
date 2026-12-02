use std::collections::HashMap;
use std::sync::{LazyLock, OnceLock};

use regex::{Regex, RegexBuilder};

use crate::error::{PostcodeError, Result};
use crate::template::{self, Template};

/// The rule table, one tab-separated row per country. See `data/SOURCES.md` for where it comes from.
const TABLE: &str = include_str!("../data/rules.tsv");

/// The postal code rules of one country.
///
/// Get one with [`country`](crate::country). A country without a postal code system is still listed: its
/// [`has_postal_codes`](Self::has_postal_codes) is `false` and every value is invalid.
#[derive(Debug)]
pub struct Country {
    iso: String,
    name: String,
    pattern: Option<String>,
    templates: Vec<Template>,
    examples: Vec<String>,
    source: String,
    regex: OnceLock<Option<Regex>>,
}

impl Country {
    fn parse(line: &str) -> Option<Self> {
        let mut columns = line.split('\t');
        let iso = columns.next()?.trim();
        let name = columns.next()?.trim();
        let pattern = columns.next()?.trim();
        let templates = columns.next()?.trim();
        let examples = columns.next()?.trim();
        let source = columns.next().unwrap_or_default().trim();

        if iso.len() != 2 || !iso.bytes().all(|byte| byte.is_ascii_uppercase()) {
            return None;
        }

        Some(Self {
            iso: iso.to_owned(),
            name: name.to_owned(),
            pattern: (!pattern.is_empty()).then(|| pattern.to_owned()),
            templates: templates
                .split('|')
                .filter(|template| !template.is_empty())
                .map(Template::parse)
                .collect(),
            examples: examples
                .split(',')
                .map(str::trim)
                .filter(|example| !example.is_empty())
                .map(str::to_owned)
                .collect(),
            source: source.to_owned(),
            regex: OnceLock::new(),
        })
    }

    /// The upper-case ISO 3166-1 alpha-2 code, for example `NL`.
    #[must_use]
    pub fn iso(&self) -> &str {
        &self.iso
    }

    /// The English name of the country.
    #[must_use]
    pub fn name(&self) -> &str {
        &self.name
    }

    /// Whether the country has a postal code system.
    #[must_use]
    pub const fn has_postal_codes(&self) -> bool {
        self.pattern.is_some()
    }

    /// The regular expression (without anchors, case-insensitive) that a postal code of this country matches. `None`
    /// for a country without postal codes.
    #[must_use]
    pub fn pattern(&self) -> Option<&str> {
        self.pattern.as_deref()
    }

    /// Valid examples in the canonical format, the first one being the most typical.
    #[must_use]
    pub fn examples(&self) -> &[String] {
        &self.examples
    }

    /// The first example.
    #[must_use]
    pub fn example(&self) -> Option<&str> {
        self.examples.first().map(String::as_str)
    }

    /// Where the rule comes from: `libaddressinput`, `geonames`, `reviewed`, with `+manual` when it was corrected by
    /// hand.
    #[must_use]
    pub fn source(&self) -> &str {
        &self.source
    }

    fn regex(&self) -> Option<&Regex> {
        self.regex
            .get_or_init(|| {
                let pattern = self.pattern.as_deref()?;

                RegexBuilder::new(&format!("^(?:{pattern})$"))
                    .unicode(false)
                    .case_insensitive(true)
                    .build()
                    .ok()
            })
            .as_ref()
    }

    /// Whether the value is a postal code of this country. Case, spaces and hyphens do not matter: `sw1a1aa` is
    /// valid for `GB`.
    #[must_use]
    pub fn is_valid(&self, code: &str) -> bool {
        self.format(code).is_ok()
    }

    /// Whether the value already is in the canonical format, as [`format`](Self::format) writes it.
    #[must_use]
    pub fn is_formatted(&self, code: &str) -> bool {
        self.format(code).is_ok_and(|formatted| formatted == code)
    }

    /// Write a postal code in the country's canonical format: `sw1a1aa` becomes `SW1A 1AA`, `1234ab` becomes
    /// `1234 AB` for `NL`, `01310100` becomes `01310-100` for `BR`.
    ///
    /// Spaces, dots and hyphens in the input are ignored, so `00 950` and `00950` both give `00-950` for `PL`. The
    /// country's own code in front of the value (`DK-1234`) is dropped, and a prefix the country writes (`LV-1050`)
    /// is added when it is missing.
    ///
    /// # Errors
    ///
    /// [`PostcodeError::NoPostalCodes`] when the country has no postal codes, [`PostcodeError::Invalid`] when the
    /// value does not match.
    pub fn format(&self, code: &str) -> Result<String> {
        if !self.has_postal_codes() {
            return Err(PostcodeError::NoPostalCodes(self.iso.clone()));
        }

        let invalid = || PostcodeError::Invalid {
            country: self.iso.clone(),
            code: code.to_owned(),
        };
        let trimmed = code.trim();
        let regex = self.regex().ok_or_else(invalid)?;

        if trimmed.is_empty() {
            return Err(invalid());
        }

        if let Some(compact) = template::compact(trimmed) {
            let stripped = compact.strip_prefix(self.iso.as_str()).filter(|rest| !rest.is_empty());

            for candidate in std::iter::once(compact.as_str()).chain(stripped) {
                for template in &self.templates {
                    if let Some(formatted) = template.apply(candidate)
                        && regex.is_match(&formatted)
                    {
                        return Ok(formatted);
                    }
                }
            }
        }

        // No template fits (a country with several lengths, or without a template): accept what the pattern accepts.
        let tidy = template::tidy(trimmed);

        if regex.is_match(&tidy) {
            return Ok(tidy);
        }

        Err(invalid())
    }
}

struct Registry {
    countries: Vec<Country>,
    index: HashMap<String, usize>,
}

static REGISTRY: LazyLock<Registry> = LazyLock::new(|| {
    let countries: Vec<Country> = TABLE
        .lines()
        .filter(|line| !line.starts_with('#') && !line.trim().is_empty())
        .filter_map(Country::parse)
        .collect();
    let index = countries
        .iter()
        .enumerate()
        .map(|(position, country)| (country.iso.clone(), position))
        .collect();

    Registry { countries, index }
});

/// The rules of a country, by ISO 3166-1 alpha-2 code in any case. `UK` is accepted as an alias of `GB`. `None` when
/// the code is not known.
#[must_use]
pub fn country(iso: &str) -> Option<&'static Country> {
    let iso = iso.trim().to_ascii_uppercase();
    let iso = if iso == "UK" { "GB" } else { iso.as_str() };
    let position = REGISTRY.index.get(iso)?;

    REGISTRY.countries.get(*position)
}

/// Every country in the table, ordered by ISO code.
#[must_use]
pub fn countries() -> &'static [Country] {
    &REGISTRY.countries
}

/// Whether the country has postal codes. `None` for an unknown country code.
#[must_use]
pub fn has_postal_codes(iso: &str) -> Option<bool> {
    country(iso).map(Country::has_postal_codes)
}

/// Whether the value is a postal code of the country. `false` for an unknown country and for a country without
/// postal codes.
///
/// ```
/// assert!(laravel_postcodes::is_valid("NL", "1234ab"));
/// assert!(!laravel_postcodes::is_valid("NL", "0123 AB"));
/// assert!(!laravel_postcodes::is_valid("HK", "999077"));
/// ```
#[must_use]
pub fn is_valid(iso: &str, code: &str) -> bool {
    country(iso).is_some_and(|country| country.is_valid(code))
}

/// Write a postal code in the country's canonical format. See [`Country::format`].
///
/// ```
/// assert_eq!(laravel_postcodes::format("GB", "sw1a1aa").unwrap(), "SW1A 1AA");
/// assert_eq!(laravel_postcodes::format("BR", "01310100").unwrap(), "01310-100");
/// ```
///
/// # Errors
///
/// [`PostcodeError::UnknownCountry`] for an unknown country code, otherwise the errors of [`Country::format`].
pub fn format(iso: &str, code: &str) -> Result<String> {
    country(iso)
        .ok_or_else(|| PostcodeError::UnknownCountry(iso.trim().to_ascii_uppercase()))?
        .format(code)
}

/// A valid example postal code for the country.
#[must_use]
pub fn example(iso: &str) -> Option<&'static str> {
    country(iso)?.example()
}
