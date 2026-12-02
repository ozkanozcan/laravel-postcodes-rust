use ::laravel::validation::{Field, InputValue, Message, RuleError, ValidationRule};

use crate::rules::country;

#[derive(Debug, Clone)]
enum Source {
    Countries(Vec<String>),
    Field(String),
}

/// A validation rule: the value must be a postal code of a country.
///
/// ```ignore
/// use laravel_postcodes::PostalCode;
///
/// #[laravel::input]
/// #[validate(anyone)]
/// pub struct Address {
///     #[validate(required, one_of("DE", "NL", "BE"))]
///     country: String,
///     // Against one country,
///     #[validate(required, PostalCode::for_country("DE"))]
///     postal_code: String,
///     // or against the country the request sends in another field.
///     #[validate(required, PostalCode::from_field("country"))]
///     billing_postal_code: String,
/// }
/// ```
///
/// This is the counterpart of `PostalCode::of()` in `axlon/laravel-postal-code-validation`. Like most rules it skips
/// missing and blank values, so combine it with `required`. Case, spaces and hyphens do not matter (`sw1a1aa` is a
/// valid `GB` code); store the canonical form with [`crate::format`].
///
/// The rule rejects the value when:
///
/// - it does not match the country's format,
/// - the country has no postal codes (`HK`, `AE`...),
/// - the country is not known, or the field that should name it is missing.
///
/// The default message is `The :attribute must be a valid postal code for :country.` Change it per field with
/// `.message(...)`; `:country` holds the country's name (or the list of names).
#[derive(Debug, Clone)]
pub struct PostalCode {
    source: Source,
}

impl PostalCode {
    /// The value must be a postal code of this country (an ISO 3166-1 alpha-2 code, any case).
    #[must_use]
    pub fn for_country(iso: &str) -> Self {
        Self::for_countries([iso])
    }

    /// The value must be a postal code of at least one of these countries.
    #[must_use]
    pub fn for_countries<I, S>(countries: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        Self {
            source: Source::Countries(
                countries
                    .into_iter()
                    .map(|iso| iso.as_ref().trim().to_ascii_uppercase())
                    .collect(),
            ),
        }
    }

    /// The value must be a postal code of the country that the request sends in another field. The name is resolved
    /// like the framework's other rules do: relative to the object that holds the field, with dots for nested
    /// fields (`"shipping.country"`).
    #[must_use]
    pub fn from_field(name: &str) -> Self {
        Self {
            source: Source::Field(name.to_owned()),
        }
    }

    /// Check a value against the countries. `Ok(())` when valid, otherwise the message to show.
    fn check(countries: &[String], code: &str) -> Result<(), String> {
        let mut known = Vec::new();
        let mut unknown = Vec::new();

        for iso in countries {
            match country(iso) {
                Some(found) if found.is_valid(code) => return Ok(()),
                Some(found) => known.push(found),
                None => unknown.push(iso.as_str()),
            }
        }

        if known.is_empty() {
            return Err(if unknown.is_empty() {
                "The :attribute cannot be checked because no country is given.".to_owned()
            } else {
                format!(
                    "The :attribute cannot be checked because the country [{}] is not known.",
                    unknown.join(", ")
                )
            });
        }

        if known.iter().all(|found| !found.has_postal_codes()) {
            let names: Vec<&str> = known.iter().map(|found| found.name()).collect();

            return Err(format!(
                "The :attribute cannot be a postal code: {} has no postal codes.",
                names.join(", ")
            ));
        }

        Err(String::new())
    }
}

impl ValidationRule for PostalCode {
    async fn validate(&self, field: &Field<'_>) -> Result<(), RuleError> {
        let Some(code) = field.value.and_then(|value| match value {
            InputValue::String(text) => Some(text.clone()),
            InputValue::Number(number) => Some(number.to_string()),
            _ => None,
        }) else {
            return Err(field.reject("The :attribute must be a valid postal code."));
        };
        let countries: Vec<String> = match &self.source {
            Source::Countries(countries) => countries.clone(),
            Source::Field(name) => field
                .get(name)
                .and_then(|value| value.as_str())
                .map(|iso| vec![iso.trim().to_ascii_uppercase()])
                .unwrap_or_default(),
        };

        match Self::check(&countries, &code) {
            Ok(()) => Ok(()),
            Err(message) if !message.is_empty() => Err(field.reject(message)),
            Err(_) => {
                let names: Vec<&str> = countries
                    .iter()
                    .filter_map(|iso| country(iso))
                    .map(|found| found.name())
                    .collect();

                Err(field.reject(
                    Message::new("The :attribute must be a valid postal code for :country.")
                        .with("country", names.join(", ")),
                ))
            }
        }
    }
}
