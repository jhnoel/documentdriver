use crate::*;

/// Checks the quoted-string forms font-family takes.
#[test]
fn quoted_names() {
    for (v, want) in [
        ("'Calibri'", "Calibri"),
        ("\"Arial Black\"", "Arial Black"),
        (r"'O\'Neil'", "O'Neil"),
        (r"'a\\b'", r"a\b"),
        ("'a;b'", "a;b"),
        ("''", ""),
        (r"'\é\日'", "é日"),
    ] {
        assert_eq!(quoted_name(v).unwrap(), want, "{v:?}");
    }
    for v in [
        "Calibri", "'Calibri", "'a' 'b'", "'a'x", "\"a'", "", "'", " 'a'", r"'\", r"'a\'",
    ] {
        assert!(quoted_name(v).unwrap_err().is(&err_quoted_name()), "{v:?}");
    }
}

/// Checks the number-with-unit grammar.
#[test]
fn measures() {
    for (v, unit, neg, want) in [
        ("12pt", "pt", false, 12.0),
        ("10.5pt", "pt", false, 10.5),
        ("-18pt", "pt", true, -18.0),
        (".5pt", "pt", false, 0.5),
        ("120%", "%", false, 120.0),
        ("0", "", false, 0.0),
    ] {
        assert_eq!(measure(v, unit, neg), Some(want), "{v:?}");
    }
    for (v, unit, neg) in [
        ("-18pt", "pt", false),
        ("12", "pt", false),
        ("pt", "pt", false),
        ("1e3pt", "pt", false),
        ("+1pt", "pt", false),
        ("1.2.3pt", "pt", false),
        (" 1pt", "pt", false),
        ("-pt", "pt", true),
        (".pt", "pt", false),
        ("12px", "pt", false),
        ("--1pt", "pt", true),
    ] {
        assert_eq!(measure(v, unit, neg), None, "{v:?}");
    }
    assert_eq!(measure(&"9".repeat(400), "", false), None);
}
