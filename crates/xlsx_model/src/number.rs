use gostd::strconv;

/// AppendNumber appends f in the form encoding/json writes a float64: the
/// shortest decimal that reads back to the same double, in plain notation
/// for magnitudes in [1e-6, 1e21) and in exponent notation otherwise, with
/// the exponent's leading zero dropped ("1e-7", "1e+21"). This is "the
/// shortest form that reads back to the same double" of §7a, and the text
/// find matches numbers against, so the two never disagree.
///
/// f must be finite; a reader never builds a NaN or an infinity (the
/// cell is left out with a note), and AppendNumber writes "null" for one
/// rather than invalid JSON.
pub fn append_number(b: &mut String, f: f64) {
    if !f.is_finite() {
        b.push_str("null");
        return;
    }
    let abs = f.abs();
    if abs != 0.0 && !(1e-6..1e21).contains(&abs) {
        let s = strconv::format_float(f, 'e', -1, 64);
        // Clean up e-09 to e-9, as encoding/json does.
        match s.split_once("e-0") {
            Some((digits, exp)) => b.extend([digits, "e-", exp]),
            None => b.push_str(&s),
        }
        return;
    }
    b.push_str(&strconv::format_float(f, 'f', -1, 64));
}

/// FormatNumber is AppendNumber as a string.
pub fn format_number(f: f64) -> String {
    let mut b = String::new();
    append_number(&mut b, f);
    b
}

/// ParseNumber parses the text of a numeric <v> (xsd:double as Excel
/// writes it: "1200", "0.1", "1E-3", "-0"). It refuses what strconv
/// accepts but a cell may not hold: NaN and infinities in any spelling,
/// hexadecimal floats, underscores, and leading or trailing space. ok is
/// false for those, and the reader leaves the cell out with a note.
pub fn parse_number(s: &str) -> Option<f64> {
    if s.is_empty() || !s.bytes().all(|c| matches!(c, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')) {
        return None;
    }
    strconv::parse_float(s, 64).ok().filter(|f| f.is_finite())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_as_encoding_json() {
        for (f, want) in [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.0, "1"),
            (-1.0, "-1"),
            (1200.0, "1200"),
            (0.1, "0.1"),
            (0.5, "0.5"),
            (1e-7, "1e-7"),
            (1e-6, "0.000001"),
            (123456789012345678.0, "123456789012345680"),
            (1e21, "1e+21"),
            (1e20, "100000000000000000000"),
            (-2.5e-9, "-2.5e-9"),
            (1.5e-10, "1.5e-10"),
            (f64::MAX, "1.7976931348623157e+308"),
            (5e-324, "5e-324"),
            (45352.5625, "45352.5625"),
            (0.1 + 0.2, "0.30000000000000004"),
        ] {
            let got = format_number(f);
            assert_eq!(got, want);
            assert_eq!(got.as_bytes(), gostd::json::marshal(&f).unwrap());
            assert_eq!(parse_number(&got), Some(f));
        }
        assert_eq!(format_number(f64::NAN), "null");
        assert_eq!(format_number(f64::INFINITY), "null");
    }

    #[test]
    fn stored_numbers() {
        for (s, want) in [("1200", 1200.0), ("0.1", 0.1), ("1E-3", 0.001), ("-0", -0.0), ("1e+21", 1e21), (".5", 0.5), ("5.", 5.0)] {
            assert_eq!(parse_number(s), Some(want), "{s:?}");
        }
        for s in ["", "NaN", "nan", "Inf", "-Infinity", "1e400", "0x10", "1_000", " 1", "1 ", "abc", "1,5", "+"] {
            assert_eq!(parse_number(s), None, "{s:?}");
        }
    }
}
