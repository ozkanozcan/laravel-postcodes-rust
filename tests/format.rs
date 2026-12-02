//! Validation and normalization for many countries, and the edge cases.

use laravel_postcodes::{PostcodeError, country, format, is_valid};

/// (country, input, canonical form)
const FORMATS: &[(&str, &str, &str)] = &[
    ("GB", "sw1a1aa", "SW1A 1AA"),
    ("GB", "SW1A 1AA", "SW1A 1AA"),
    ("GB", "m11ae", "M1 1AE"),
    ("GB", "cr2 6xh", "CR2 6XH"),
    ("GB", "ec1a-1bb", "EC1A 1BB"),
    ("GB", "gir0aa", "GIR 0AA"),
    ("GB", "b338th", "B33 8TH"),
    ("GB", "BFPO 61", "BFPO 61"),
    ("GG", "gy11aa", "GY1 1AA"),
    ("JE", "je2 3xp", "JE2 3XP"),
    ("IM", "im99 1pS", "IM99 1PS"),
    ("NL", "1234ab", "1234 AB"),
    ("NL", "1234  AB", "1234 AB"),
    ("NL", "2490aa", "2490 AA"),
    ("CA", "k1a0b1", "K1A 0B1"),
    ("CA", "H3Z-2Y7", "H3Z 2Y7"),
    ("PL", "00950", "00-950"),
    ("PL", "00 950", "00-950"),
    ("PL", "32-015", "32-015"),
    ("BR", "01310100", "01310-100"),
    ("BR", "70002-900", "70002-900"),
    ("JP", "1000001", "100-0001"),
    ("JP", "154-0023", "154-0023"),
    ("US", "90210", "90210"),
    ("US", "902101234", "90210-1234"),
    ("US", "90210 1234", "90210-1234"),
    ("PR", "00930", "00930"),
    ("DE", "10115", "10115"),
    ("DE", "01067", "01067"),
    ("FR", "75008", "75008"),
    ("FR", "75 008", "75008"),
    ("IT", "00144", "00144"),
    ("ES", "28013", "28013"),
    ("PT", "1250096", "1250-096"),
    ("PT", "2725-079", "2725-079"),
    ("SE", "11122", "111 22"),
    ("SE", "SE-111 22", "111 22"),
    ("DK", "DK-2100", "2100"),
    ("DK", "2100", "2100"),
    ("NO", "0150", "0150"),
    ("FI", "00100", "00100"),
    ("FI", "FI-00100", "00100"),
    ("AT", "1010", "1010"),
    ("CH", "8001", "8001"),
    ("BE", "1000", "1000"),
    ("LU", "2520", "L-2520"),
    ("LU", "L-2520", "L-2520"),
    ("CZ", "11000", "110 00"),
    ("SK", "81101", "811 01"),
    ("GR", "10431", "104 31"),
    ("LV", "1050", "LV-1050"),
    ("LV", "lv-1050", "LV-1050"),
    ("LT", "01100", "01100"),
    ("EE", "10111", "10111"),
    ("IE", "a65f4e2", "A65 F4E2"),
    ("IE", "D6W 1234", "D6W 1234"),
    ("MT", "vlt1117", "VLT 1117"),
    ("IN", "110001", "110001"),
    ("CN", "100000", "100000"),
    ("KR", "03051", "03051"),
    ("TW", "106", "106"),
    ("SG", "018956", "018956"),
    ("AU", "2000", "2000"),
    ("NZ", "6011", "6011"),
    ("MX", "01000", "01000"),
    ("AR", "c1425dkf", "C1425DKF"),
    ("AR", "1425", "1425"),
    ("RU", "101000", "101000"),
    ("TR", "34000", "34000"),
    ("UA", "01001", "01001"),
    ("ZA", "0001", "0001"),
    ("SA", "11564", "11564"),
    ("IL", "6100000", "6100000"),
    ("IR", "1136812345", "11368-12345"),
    ("KY", "ky11100", "KY1-1100"),
    ("FK", "fiqq1zz", "FIQQ 1ZZ"),
    ("BM", "hm12", "HM 12"),
    ("IS", "101", "101"),
    ("HR", "10000", "10000"),
    ("SI", "SI-1000", "1000"),
    ("AD", "ad500", "AD500"),
    ("MC", "98000", "98000"),
    ("SM", "47890", "47890"),
    ("VA", "00120", "00120"),
    ("AZ", "AZ 1000", "1000"),
    ("GH", "ga1234567", "GA-123-4567"),
];

#[test]
fn formats_postal_codes_of_many_countries() {
    let mut countries: Vec<&str> = FORMATS.iter().map(|(iso, ..)| *iso).collect();

    countries.sort_unstable();
    countries.dedup();
    assert!(countries.len() >= 40, "only {} countries", countries.len());

    for (iso, input, expected) in FORMATS {
        assert_eq!(format(iso, input).as_deref(), Ok(*expected), "{iso} {input:?}");
        assert!(is_valid(iso, input), "{iso} {input:?} should be valid");
    }
}

/// (country, input)
const INVALID: &[(&str, &str)] = &[
    ("GB", "ABCDEFG"),
    ("GB", "SW1A 1A"),
    ("GB", "QQ1 1AA"),
    ("GB", "SW1A 1AAA"),
    ("NL", "0123 AB"),
    ("NL", "1234 SS"),
    ("NL", "1234"),
    ("NL", "1234 A"),
    ("CA", "D1A 0B1"),
    ("CA", "K1A 0B"),
    ("CA", "11A 0B1"),
    ("PL", "0095"),
    ("BR", "0131-010"),
    ("JP", "100-000"),
    ("US", "9021"),
    ("US", "902101"),
    ("US", "ABCDE"),
    ("DE", "1011"),
    ("DE", "101155"),
    ("DE", "ABCDE"),
    ("FR", "7500"),
    ("IT", "0014"),
    ("ES", "2801"),
    ("PT", "1250-09"),
    ("SE", "1112"),
    ("CZ", "1100"),
    ("LV", "LV-12345"),
    ("IE", "A65 F4E"),
    ("IE", "B65 F4E2"),
    ("IN", "11000"),
    ("AU", "20000"),
    ("MT", "VLT 1"),
    ("KY", "KY9-1100"),
];

#[test]
fn rejects_malformed_postal_codes() {
    for (iso, input) in INVALID {
        assert!(!is_valid(iso, input), "{iso} {input:?} should be invalid");
        assert_eq!(
            format(iso, input),
            Err(PostcodeError::Invalid {
                country: (*iso).to_owned(),
                code: (*input).to_owned()
            }),
            "{iso} {input:?}"
        );
    }
}

#[test]
fn edge_cases() {
    // Empty and whitespace-only values are invalid.
    assert!(!is_valid("DE", ""));
    assert!(!is_valid("DE", "   "));
    // Surrounding whitespace and mixed separators are tolerated.
    assert_eq!(format("DE", "  10115 \n").unwrap(), "10115");
    assert_eq!(format("GB", "sw1a\t1aa").unwrap(), "SW1A 1AA");
    assert_eq!(format("PL", "00.950").unwrap(), "00-950");
    // Separators are ignored wherever they stand.
    assert_eq!(format("PL", "009-50").unwrap(), "00-950");
    // Anything but letters, digits and separators is refused, even when the pattern could swallow it.
    assert!(!is_valid("DE", "10115;"));
    assert!(!is_valid("DE", "<10115>"));
    assert!(!is_valid("GB", "SW1A_1AA"));
    assert!(!is_valid("DE", "1011\u{0663}"), "non-ASCII digits are not digits");
    assert!(!is_valid("DE", "10115\u{0000}"));
    // Very long input is rejected quickly.
    assert!(!is_valid("DE", &"1".repeat(10_000)));
    // Letters of the wrong class do not slip through the template.
    assert!(!is_valid("US", "A0210"));
    // The country code is case-insensitive and trimmed.
    assert!(is_valid("nl", "1234ab"));
    assert!(is_valid(" Nl ", "1234ab"));
    assert!(is_valid("UK", "sw1a1aa"));
    // Formatting is idempotent.
    for (iso, input, _) in FORMATS {
        let once = format(iso, input).unwrap();

        assert_eq!(format(iso, &once).unwrap(), once, "{iso} {input:?}");
        assert!(country(iso).unwrap().is_formatted(&once));
    }
    assert!(!country("NL").unwrap().is_formatted("1234ab"));
}

#[test]
fn countries_without_postal_codes() {
    for iso in ["HK", "AE", "QA", "AO", "BS", "FJ", "ZW", "UG", "PA", "MO", "KP", "DJ"] {
        assert_eq!(has_postal_codes(iso), Some(false), "{iso}");
        assert_eq!(
            format(iso, "12345"),
            Err(PostcodeError::NoPostalCodes(iso.to_owned())),
            "{iso}"
        );
        assert!(!is_valid(iso, "12345"));
    }

    assert_eq!(has_postal_codes("DE"), Some(true));
    assert_eq!(has_postal_codes("XX"), None);
    assert_eq!(format("XX", "1"), Err(PostcodeError::UnknownCountry("XX".to_owned())));
}

#[test]
fn examples_and_metadata() {
    assert_eq!(laravel_postcodes::example("DE"), Some("26133"));
    assert_eq!(laravel_postcodes::example("HK"), None);
    assert_eq!(country("NL").unwrap().name(), "The Netherlands");
    assert_eq!(country("IE").unwrap().source(), "libaddressinput+manual");
    assert!(country("GB").unwrap().pattern().unwrap().contains("BFPO"));
}

use laravel_postcodes::has_postal_codes;
