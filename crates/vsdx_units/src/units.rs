/// CoreEnd returns the end of the numeric part of the number at s[i:]:
/// digits, an optional fraction and an optional exponent. The exponent
/// is taken only when an e or E is followed by an optional sign and a
/// digit, so 1E-4 is one number and a trailing E is a unit.
pub fn core_end(s: &str, i: i64) -> i64 {
    let b = s.as_bytes();
    let digits = |mut j: usize| {
        while b.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        j
    };
    let mut j = digits(i as usize);
    if b.get(j) == Some(&b'.') {
        j = digits(j + 1);
    }
    if matches!(b.get(j), Some(b'e' | b'E')) {
        let mut k = j + 1;
        if matches!(b.get(k), Some(b'+' | b'-')) {
            k += 1;
        }
        if b.get(k).is_some_and(u8::is_ascii_digit) {
            j = digits(k);
        }
    }
    j as i64
}

/// Split parses s, the whole text of one number literal with an
/// optional unit (0.24PT, 25.4MM, 1E-4), into its value and its unit
/// as written. ok is false when s is not one such literal (a sign, a
/// space or anything after the unit's letters included) or its value
/// is not finite.
pub fn split(s: &str) -> Option<(f64, String)> {
    let b = s.as_bytes();
    let starts = match b {
        [b'.', c, ..] => c.is_ascii_digit(),
        [c, ..] => c.is_ascii_digit(),
        [] => false,
    };
    if !starts {
        return None;
    }
    let end = core_end(s, 0) as usize;
    if !b[end..].iter().all(u8::is_ascii_alphabetic) {
        return None;
    }
    let v = gostd::strconv::parse_float(&s[..end], 64).ok()?;
    if !v.is_finite() {
        return None;
    }
    Some((v, s[end..].to_string()))
}

/// Convert converts v in the given unit to internal units (inches for
/// a length, radians for an angle): the closed list of decision (c)
/// (IN, FT, MM, CM, M, PT, DEG, RAD, and none) plus the implicit units
/// DL, DP, DT (drawing, page and text lengths, already in internal
/// inches) and DA (angle, already in internal radians). Division by
/// the exact per-inch count keeps 25.4MM exactly 1.
pub fn convert(v: f64, unit: &str) -> Option<f64> {
    let is = |u: &str| ascii::equal_fold(unit, u);
    if unit.is_empty() || is("IN") || is("DL") || is("DP") || is("DT") || is("RAD") || is("DA") {
        Some(v)
    } else if is("FT") {
        Some(v * 12.0)
    } else if is("MM") {
        Some(v / 25.4)
    } else if is("CM") {
        Some(v / 2.54)
    } else if is("M") {
        Some(v / 0.0254)
    } else if is("PT") {
        Some(v / 72.0)
    } else if is("DEG") {
        Some(v * std::f64::consts::PI / 180.0)
    } else {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// split on the literal forms THEMEVAL defaults take, and on texts
    /// that are not one literal.
    #[test]
    fn splits_literals() {
        for (s, want) in [
            ("0.24PT", Some((0.24, "PT"))),
            ("0DT", Some((0.0, "DT"))),
            ("0.0033333333333333DT", Some((0.0033333333333333, "DT"))),
            ("15", Some((15.0, ""))),
            (".5IN", Some((0.5, "IN"))),
            ("1E-4", Some((1e-4, ""))),
            ("1E", Some((1.0, "E"))),
            ("", None),
            (".", None),
            ("-1", None),
            ("1 PT", None),
            ("1PT2", None),
            ("1é", None),
            ("PT", None),
            ("1e999", None),
        ] {
            assert_eq!(split(s), want.map(|(v, u)| (v, u.to_string())), "{s}");
        }
    }

    /// The unit table: exact factors, the implicit internal units and an
    /// unknown unit.
    #[test]
    fn converts_units() {
        for (v, unit, want) in [
            (72.0, "PT", Some(1.0)),
            (25.4, "MM", Some(1.0)),
            (1.0, "FT", Some(12.0)),
            (0.5, "dt", Some(0.5)),
            (1.0, "XX", None),
        ] {
            assert_eq!(convert(v, unit), want, "{v}{unit}");
        }
    }
}
