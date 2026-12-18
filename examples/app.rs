//! The provider, the formatter and the validation rule in a tiny application.
//!
//! ```shell
//! cargo run --example app
//! ```
//!
//! In a real application you register `PostcodesServiceProvider` in `src/app.rs`. The rule goes in `#[validate(...)]`
//! of an input struct; here it is called directly.

use laravel::Application;
use laravel::prelude::*;
use laravel_postcodes::{PostalCode, PostcodeFormatter, PostcodesServiceProvider};

#[laravel::input]
#[validate(anyone)]
pub struct Address {
    #[validate(required, one_of(["DE", "NL", "GB"]))]
    country: String,
    #[validate(required, PostalCode::from_field("country"))]
    postal_code: String,
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> laravel::Result<()> {
    let app = Application::configure()
        .with_providers(|providers| {
            providers.add(PostcodesServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/address", async |Valid(address): Valid<Address>| {
                    // Store the canonical form.
                    laravel_postcodes::format(&address.country, &address.postal_code).unwrap_or(address.postal_code)
                });
            });
        })
        .create();
    let formatter = app.resolve::<PostcodeFormatter>().await;

    println!("{}", formatter.format_or_original("NL", "1234ab"));

    Ok(())
}
