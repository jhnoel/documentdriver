use gostd::strconv;
use std::fmt::Write;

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
    if abs < 1e15 && f as i64 as f64 == f && f != 0.0 {
        let _ = write!(b, "{}", f as i64);
        return;
    }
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
    if s.is_empty()
        || !s
            .bytes()
            .all(|c| matches!(c, b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-'))
    {
        return None;
    }
    if let Some(f) = short_decimal(s) {
        return Some(f);
    }
    strconv::parse_float(s, 64).ok().filter(|f| f.is_finite())
}

/// The powers of ten short_decimal divides by.
static TENS: [f64; 16] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

/// short_decimal is the value of a plain number of at most 15 digits: its
/// digits and the power of ten that divides them are exact doubles, so the
/// quotient is the nearest one.
fn short_decimal(s: &str) -> Option<f64> {
    let b = s.strip_prefix('-').unwrap_or(s).as_bytes();
    if b.len() > 16 || !b.first()?.is_ascii_digit() || !b.last()?.is_ascii_digit() {
        return None;
    }
    let (mut n, mut digits, mut point) = (0u64, 0usize, None);
    for &c in b {
        match c {
            b'0'..=b'9' => (n, digits) = (n * 10 + u64::from(c - b'0'), digits + 1),
            b'.' if point.is_none() => point = Some(digits),
            _ => return None,
        }
    }
    if digits > 15 {
        return None;
    }
    let f = n as f64 / TENS.get(point.map_or(0, |p| digits - p))?;
    Some(if b.len() < s.len() { -f } else { f })
}

/// is_plain_number reports whether s is digits, with a fraction or a minus
/// sign or neither: a number parse_number reads, short enough to be finite.
pub fn is_plain_number(s: &str) -> bool {
    let s = s.strip_prefix('-').unwrap_or(s);
    let (int, frac) = s.split_once('.').unwrap_or((s, "0"));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|c| c.is_ascii_digit());
    s.len() <= 300 && digits(int) && digits(frac)
}

/// is_shown_number reports whether s is the text format_number gives for the
/// number parse_number reads in it. It answers from the text alone, and so
/// only for a plain number of at most 15 digits: no two of those read as the
/// same double, so none has a shorter form but by its zeros. False means
/// that the number has to be read.
pub fn is_shown_number(s: &str) -> bool {
    let b = s.strip_prefix('-').unwrap_or(s).as_bytes();
    let digit = |c: &u8| c.is_ascii_digit();
    let int = b
        .iter()
        .position(|c| !c.is_ascii_digit())
        .unwrap_or(b.len());
    if int == 0 || int > 1 && b[0] == b'0' {
        return false;
    }
    match &b[int..] {
        [] => b.len() <= 15 && (b[0] != b'0' || b.len() == s.len()),
        // Below 1e-6 a number is shown with an exponent.
        [b'.', frac @ .., last @ b'1'..=b'9'] => {
            b.len() <= 16
                && frac.iter().all(digit)
                && (b[0] != b'0' || frac.iter().chain([last]).take(6).any(|&c| c != b'0'))
        }
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_known_by_their_text() {
        for (s, plain, shown) in [
            ("0", true, true),
            ("-0", true, false),
            ("1200", true, true),
            ("-1200", true, true),
            ("007", true, false),
            ("999999999999999", true, true),
            ("9999999999999999", true, false),
            ("0.5", true, true),
            ("-12.25", true, true),
            ("1.50", true, false),
            ("1.0", true, false),
            ("0.000001", true, true),
            ("0.0000001", true, false),
            ("0.00000012", true, false),
            ("1.23456789012345", true, true),
            ("1.234567890123456", true, false),
            ("0.30000000000000004", true, false),
            ("", false, false),
            ("-", false, false),
            (".5", false, false),
            ("5.", false, false),
            ("1.2.3", false, false),
            ("--1", false, false),
            ("+1", false, false),
            ("1e5", false, false),
            ("x", false, false),
        ] {
            assert_eq!(
                (is_plain_number(s), is_shown_number(s)),
                (plain, shown),
                "{s:?}"
            );
        }
        assert!(!is_plain_number(&"9".repeat(400)));
    }

    /// The short ways to read and write a number give what strconv does.
    #[test]
    fn short_ways() {
        for s in include_str!("../../xlsx_read/testdata/find/cells.txt")
            .lines()
            .filter_map(|l| l.strip_prefix("|<v>")?.strip_suffix("</v>"))
        {
            let Some(f) = short_decimal(s) else { continue };
            assert_eq!(
                f.to_bits(),
                strconv::parse_float(s, 64).unwrap().to_bits(),
                "{s}"
            );
        }
        for f in [
            0.0,
            -0.0,
            1.0,
            -7.0,
            0.5,
            1200.0,
            999999999999999.0,
            -999999999999999.0,
            1e15,
            1e15 + 2.0,
            1e20,
        ] {
            assert_eq!(
                format_number(f),
                strconv::format_float(f, 'f', -1, 64),
                "{f}"
            );
        }
    }

    /// What the text alone tells is what reading the number tells.
    #[test]
    fn shown_numbers_read_back() {
        let mut x = 0x9e37_79b9_7f4a_7c15u64;
        let mut shown = 0;
        for i in 0..300_000 {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let n = (x >> 8) % 10u64.pow(1 + (x % 17) as u32);
            let mut text = n.to_string();
            if i % 4 > 0 {
                let point = (x >> 32) as usize % 12;
                while text.len() <= point {
                    text.insert(0, '0');
                }
                text.insert(text.len() - point, '.');
            }
            if i % 5 == 0 {
                text.insert(0, '-');
            }
            let read = parse_number(&text).map(format_number);
            assert_eq!(
                parse_number(&text).map(f64::to_bits),
                text.parse().ok().map(f64::to_bits),
                "{text}"
            );
            if is_shown_number(&text) {
                shown += 1;
                assert_eq!(read.as_deref(), Some(&*text));
            }
            assert!(!is_plain_number(&text) || read.is_some(), "{text}");
        }
        assert!(shown > 100_000, "{shown}");
    }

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
        for (s, want) in [
            ("1200", 1200.0),
            ("0.1", 0.1),
            ("1E-3", 0.001),
            ("-0", -0.0),
            ("1e+21", 1e21),
            (".5", 0.5),
            ("5.", 5.0),
        ] {
            assert_eq!(parse_number(s), Some(want), "{s:?}");
        }
        for s in [
            "",
            "NaN",
            "nan",
            "Inf",
            "-Infinity",
            "1e400",
            "0x10",
            "1_000",
            " 1",
            "1 ",
            "abc",
            "1,5",
            "+",
        ] {
            assert_eq!(parse_number(s), None, "{s:?}");
        }
    }
}
