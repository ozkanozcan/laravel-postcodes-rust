//! The `PostalCode` validation rule through the framework's own test client.
#![cfg(feature = "laravel")]

mod common;

use laravel::testing::prelude::*;

#[tokio::test]
async fn a_fixed_country() {
    let app = common::configure().create();

    app.post("/german")
        .json(json!({ "postal_code": "10115" }))
        .await
        .assert_successful();
    app.post("/german")
        .json(json!({ "postal_code": "1011" }))
        .await
        .assert_status(422)
        .assert_invalid(&["postal_code"])
        .assert_invalid_messages(&[("postal_code", "valid postal code for Germany")]);
    app.post("/german")
        .json(json!({ "postal_code": "" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("postal_code", "required")]);
}

#[tokio::test]
async fn only_text_is_accepted_for_a_text_field() {
    let app = common::configure().create();

    // A `String` field refuses numbers and lists before the rule runs, so leading zeros are never lost.
    for value in [json!(10115), json!([1, 2]), json!(true)] {
        app.post("/german")
            .json(json!({ "postal_code": value }))
            .await
            .assert_status(422)
            .assert_invalid(&["postal_code"]);
    }
}

#[tokio::test]
async fn one_of_several_countries() {
    let app = common::configure().create();

    for code in ["1234 AB", "1234ab", "1000", "L-2520"] {
        app.post("/benelux")
            .json(json!({ "postal_code": code }))
            .await
            .assert_successful();
    }

    app.post("/benelux")
        .json(json!({ "postal_code": "10115" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("postal_code", "Netherlands, Belgium, Luxembourg")]);
}

#[tokio::test]
async fn the_country_from_another_field() {
    let app = common::configure().create();

    app.post("/address")
        .json(json!({ "country": "NL", "postal_code": "1234ab" }))
        .await
        .assert_successful();
    app.post("/address")
        .json(json!({ "country": "nl", "postal_code": "1234 AB" }))
        .await
        .assert_successful();
    app.post("/address")
        .json(json!({ "country": "GB", "postal_code": "sw1a1aa" }))
        .await
        .assert_successful();
    app.post("/address")
        .json(json!({ "country": "NL", "postal_code": "10115" }))
        .await
        .assert_status(422)
        .assert_invalid(&["postal_code"])
        .assert_invalid_messages(&[("postal_code", "valid postal code for The Netherlands")]);
    app.post("/address")
        .json(json!({ "country": "DE", "postal_code": "1234 AB" }))
        .await
        .assert_status(422);
}

#[tokio::test]
async fn a_missing_unknown_or_postcodeless_country_rejects_the_value() {
    let app = common::configure().create();

    app.post("/address")
        .json(json!({ "postal_code": "10115" }))
        .await
        .assert_status(422)
        .assert_invalid(&["country", "postal_code"])
        .assert_invalid_messages(&[("postal_code", "no country is given")]);
    app.post("/address")
        .json(json!({ "country": "XX", "postal_code": "10115" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("postal_code", "country [XX] is not known")]);
    app.post("/address")
        .json(json!({ "country": "HK", "postal_code": "999077" }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("postal_code", "Hong Kong has no postal codes")]);
}

#[tokio::test]
async fn nested_fields_and_custom_messages() {
    let app = common::configure().create();

    app.post("/order")
        .json(json!({
            "shipping": { "country": "PL", "postal_code": "00-950" },
            "billing_postal_code": "00950"
        }))
        .await
        .assert_successful();
    app.post("/order")
        .json(json!({
            "shipping": { "country": "PL", "postal_code": "00-950" },
            "billing_postal_code": "ABC"
        }))
        .await
        .assert_status(422)
        .assert_invalid_messages(&[("billing_postal_code", "Check the billing postal code for Poland.")]);
}
