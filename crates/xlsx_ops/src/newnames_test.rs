//! The words and characters of new names.
use crate::*;

/// TRUE and FALSE are logical values in a formula, so they are no names.
#[test]
fn new_name_words() {
    for (name, want) in [
        ("TRUE", false),
        ("False", false),
        ("true", false),
        ("Truest", true),
        ("R", false),
        ("Tax", true),
    ] {
        assert_eq!(valid_defined_name(name), want, "{name}");
    }
}

/// A sheet name holds characters XML allows.
#[test]
fn new_sheet_name_characters() {
    for (name, want) in [
        ("a\u{FFFE}b", false),
        ("a\u{FFFF}", false),
        ("a\u{FFFD}b", true),
        ("Größe 😀", true),
    ] {
        assert_eq!(sheet_name_problem(name).is_empty(), want, "{name}");
    }
}
