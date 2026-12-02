//! Validate and format postal codes without the framework.
//!
//! ```shell
//! cargo run --example plain --no-default-features
//! ```

use laravel_postcodes::{PostcodeError, country, format, is_valid};

fn main() {
    for (iso, input) in [
        ("GB", "sw1a1aa"),
        ("NL", "1234ab"),
        ("CA", "k1a0b1"),
        ("PL", "00950"),
        ("BR", "01310100"),
        ("JP", "1000001"),
        ("US", "902101234"),
        ("LV", "1050"),
    ] {
        println!(
            "{iso} {input:>10} -> {}",
            format(iso, input).unwrap_or_else(|error| error.to_string())
        );
    }

    println!("valid DE 10115: {}", is_valid("DE", "10115"));
    println!("valid DE 1011: {}", is_valid("DE", "1011"));

    // Countries without postal codes are listed, but nothing is valid for them.
    match format("HK", "999077") {
        Err(PostcodeError::NoPostalCodes(iso)) => println!("{iso} has no postal codes"),
        other => println!("unexpected: {other:?}"),
    }

    if let Some(netherlands) = country("NL") {
        println!(
            "{}: pattern {:?}, example {:?}",
            netherlands.name(),
            netherlands.pattern(),
            netherlands.example()
        );
    }
}
