/// Why a postal code could not be validated or formatted.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PostcodeError {
    /// The country code is not an ISO 3166-1 alpha-2 code this crate knows.
    #[error("Unknown country [{0}]")]
    UnknownCountry(String),
    /// The country has no postal code system, so no value can be valid.
    #[error("{0} has no postal codes")]
    NoPostalCodes(String),
    /// The value does not match the country's postal code format.
    #[error("[{code}] is not a valid postal code for {country}")]
    Invalid {
        /// The upper-case country code.
        country: String,
        /// The value that was checked.
        code: String,
    },
}

/// A specialized result for postal code operations.
pub type Result<T, E = PostcodeError> = std::result::Result<T, E>;
