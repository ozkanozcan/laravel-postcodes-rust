use crate::error::{PostcodeError, Result};
use crate::integration::config::PostcodesConfig;

/// Formats postal codes for display, with an optional default country. The provider registers one built from
/// `POSTCODES_DEFAULT_COUNTRY` as a singleton.
///
/// ```ignore
/// let formatter = laravel::resolve::<PostcodeFormatter>().await?;
/// assert_eq!(formatter.format("NL", "1234ab")?, "1234 AB");
/// assert_eq!(formatter.format_or_original("NL", "oops"), "OOPS");
/// ```
///
/// The same functions exist without the framework: [`crate::format`] and [`crate::is_valid`].
#[derive(Debug, Clone, Default)]
pub struct PostcodeFormatter {
    default_country: Option<String>,
}

impl PostcodeFormatter {
    /// A formatter without a default country.
    #[must_use]
    pub const fn new() -> Self {
        Self { default_country: None }
    }

    /// A formatter that assumes this country (an ISO code) when [`format_default`](Self::format_default) is used.
    #[must_use]
    pub fn with_default_country(mut self, iso: impl Into<String>) -> Self {
        self.default_country = Some(iso.into().trim().to_ascii_uppercase());
        self
    }

    /// A formatter built from the configuration section.
    #[must_use]
    pub fn from_config(config: &PostcodesConfig) -> Self {
        Self {
            default_country: config
                .default_country
                .as_deref()
                .map(str::trim)
                .filter(|iso| !iso.is_empty())
                .map(str::to_ascii_uppercase),
        }
    }

    /// The default country, an upper-case ISO code.
    #[must_use]
    pub fn default_country(&self) -> Option<&str> {
        self.default_country.as_deref()
    }

    /// Write a postal code in the canonical format of the country.
    ///
    /// # Errors
    ///
    /// The country is unknown or has no postal codes, or the value does not match its format.
    pub fn format(&self, country: &str, code: &str) -> Result<String> {
        crate::format(country, code)
    }

    /// Write a postal code in the format of the default country.
    ///
    /// # Errors
    ///
    /// No default country is configured ([`PostcodeError::UnknownCountry`] with an empty code), or the errors of
    /// [`format`](Self::format).
    pub fn format_default(&self, code: &str) -> Result<String> {
        match self.default_country.as_deref() {
            Some(country) => crate::format(country, code),
            None => Err(PostcodeError::UnknownCountry(String::new())),
        }
    }

    /// Like [`format`](Self::format), but a value that cannot be formatted comes back trimmed and upper-cased instead
    /// of failing. For display, where an old or foreign value should still show.
    #[must_use]
    pub fn format_or_original(&self, country: &str, code: &str) -> String {
        crate::format(country, code)
            .unwrap_or_else(|_| code.split_whitespace().collect::<Vec<_>>().join(" ").to_uppercase())
    }

    /// Whether the value is a postal code of the country.
    #[must_use]
    pub fn is_valid(&self, country: &str, code: &str) -> bool {
        crate::is_valid(country, code)
    }

    /// A valid example for the country, for placeholders and error messages.
    #[must_use]
    pub fn example(&self, country: &str) -> Option<&'static str> {
        crate::example(country)
    }
}
