#![allow(dead_code)]

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::prelude::*;
use laravel_postcodes::{PostalCode, PostcodesServiceProvider};

#[laravel::input]
#[validate(anyone)]
pub struct Address {
    #[validate(required)]
    pub country: String,
    #[validate(required, PostalCode::from_field("country"))]
    pub postal_code: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct GermanAddress {
    #[validate(required, PostalCode::for_country("DE"))]
    pub postal_code: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct BeneluxAddress {
    #[validate(required, PostalCode::for_countries(["NL", "BE", "LU"]))]
    pub postal_code: String,
}

#[laravel::input]
#[validate(anyone)]
pub struct Order {
    #[validate(required)]
    pub shipping: Address,
    #[validate(required, PostalCode::from_field("shipping.country").message("Check the :attribute for :country."))]
    pub billing_postal_code: String,
}

/// A test application with the provider and the routes that validate postal codes.
pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_providers(|providers| {
            providers.add(PostcodesServiceProvider);
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/address", async |Valid(_form): Valid<Address>| "ok");
                route.post("/german", async |Valid(_form): Valid<GermanAddress>| "ok");
                route.post("/benelux", async |Valid(_form): Valid<BeneluxAddress>| "ok");
                route.post("/order", async |Valid(_form): Valid<Order>| "ok");
            });
        })
}
