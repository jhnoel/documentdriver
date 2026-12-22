use crate::*;
use ooxml_schema as schema;
use std::sync::LazyLock;

/// maxTypeDepth bounds the walk through simple type derivations; a chain
/// deeper than this is accepted, as docxdriver did.
pub(crate) const MAX_TYPE_DEPTH: i64 = 16;

impl ContentModel {
    /// valid reports whether value is in the lexical space of simple type
    /// name. The tables resolve a type through its restriction chain (the
    /// built-in it ends in, the most derived enumeration, every step's
    /// pattern, the bounds and lengths); checking those is checking each step,
    /// as docxdriver did.
    pub(crate) fn valid(&self, name: &str, value: &str, depth: i64) -> bool {
        if depth > MAX_TYPE_DEPTH {
            return true;
        }
        if let Some(b) = name.strip_prefix("xsd:") {
            return builtin_valid(b, value);
        }
        let Some(st) = schema::simple_type(name) else {
            return true;
        };
        if !st.union.is_empty() {
            return st.union.iter().any(|u| self.valid(u, value, depth + 1));
        }
        let builtin = st.base.strip_prefix("xsd:").unwrap_or(st.base);
        let mut value = value;
        if builtin != "string" && builtin != "anySimpleType" {
            value = gostd::strings::trim_space(value);
        }
        if !builtin_valid(builtin, value) {
            return false;
        }
        if !st.enum_.is_empty() && !st.enum_.contains(&value) {
            return false;
        }
        if st
            .patterns
            .iter()
            .any(|p| self.pattern(p).is_some_and(|re| !re.matches(value)))
        {
            return false;
        }
        let length = if builtin == "hexBinary" {
            value.len() / 2
        } else {
            value.chars().count()
        } as i64;
        if st.length > 0 && length != st.length
            || st.min_len > 0 && length < st.min_len
            || st.max_len > 0 && length > st.max_len
        {
            return false;
        }
        if let Some(v) = finite_number(value)
            && (st.has_min && v < st.min as f64 || st.has_max && v > st.max as f64)
        {
            return false;
        }
        true
    }
}

/// isDigit reports whether c is an ASCII digit.
pub(crate) fn is_digit(c: u8) -> bool {
    c.is_ascii_digit()
}

/// finiteNumber parses a finite number, as docxdriver did: an optional
/// sign, decimal digits, an optional fraction and exponent.
pub(crate) fn finite_number(s: &str) -> Option<f64> {
    s.parse::<f64>().ok().filter(|v| v.is_finite())
}

/// integerIn reports whether value is an integer in the range lo to hi
/// (None: any integer). An integer outside 128 bits, which docxdriver
/// parsed with, is valid only for an unbounded type.
pub(crate) fn integer_in(value: &str, range: Option<(i128, i128)>) -> bool {
    let digits = value.strip_prefix(['+', '-']).unwrap_or(value);
    if digits.is_empty() || !digits.bytes().all(is_digit) {
        return false;
    }
    let Some((lo, hi)) = range else {
        return true;
    };
    value.parse::<i128>().is_ok_and(|v| lo <= v && v <= hi)
}

/// integerRange returns the values of a bounded XSD integer type.
pub(crate) fn integer_range(builtin: &str) -> Option<(i128, i128)> {
    Some(match builtin {
        "nonNegativeInteger" => (0, i128::MAX),
        "positiveInteger" => (1, i128::MAX),
        "long" => (i64::MIN.into(), i64::MAX.into()),
        "int" => (i32::MIN.into(), i32::MAX.into()),
        "short" => (i16::MIN.into(), i16::MAX.into()),
        "byte" => (i8::MIN.into(), i8::MAX.into()),
        "unsignedLong" => (0, u64::MAX.into()),
        "unsignedInt" => (0, u32::MAX.into()),
        "unsignedShort" => (0, u16::MAX.into()),
        "unsignedByte" => (0, u8::MAX.into()),
        _ => return None,
    })
}

/// builtinValid checks the lexical form of an XSD built-in type.
pub(crate) fn builtin_valid(builtin: &str, raw: &str) -> bool {
    if matches!(
        builtin,
        "string" | "anySimpleType" | "normalizedString" | "anyURI"
    ) {
        return true;
    }
    let value = gostd::strings::trim_space(raw);
    if let Some(range) = integer_range(builtin) {
        return integer_in(value, Some(range));
    }
    match builtin {
        "boolean" => matches!(value, "true" | "false" | "1" | "0"),
        "integer" => integer_in(value, None),
        "decimal" => {
            let body = value.strip_prefix(['+', '-']).unwrap_or(value);
            !body.is_empty()
                && body != "."
                && body.bytes().filter(|&c| c == b'.').count() <= 1
                && body.bytes().all(|c| is_digit(c) || c == b'.')
        }
        // XSD 1.0 spells the specials INF, -INF and NaN only; docxdriver
        // also accepted Rust's inf, infinity and nan in any case and sign.
        "double" | "float" => {
            matches!(value, "INF" | "-INF" | "NaN")
                || !value.contains(['i', 'I', 'n', 'N']) && value.parse::<f64>().is_ok()
        }
        "hexBinary" => value.len().is_multiple_of(2) && is_hex_string(value),
        "base64Binary" => value
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || b"+/= \n\r\t".contains(&c)),
        "NCName" | "ID" | "IDREF" => is_nc_name(value),
        "dateTime" => is_date_time(value),
        // token and NMTOKEN too.
        _ => true,
    }
}

/// isHexString reports whether s consists only of hexadecimal digits.
pub(crate) fn is_hex_string(s: &str) -> bool {
    s.bytes().all(|c| c.is_ascii_hexdigit())
}

/// dateTimeRE is xsd:dateTime: -?YYYY-MM-DDThh:mm:ss(.s+)?(Z|(+|-)hh:mm)?.
static DATE_TIME_RE: LazyLock<Option<Pattern>> = LazyLock::new(|| {
    Pattern::new(
        r"-?\d{4,}-(0[1-9]|1[0-2])-(0[1-9]|[12]\d|3[01])T([01]\d|2[0-3]):[0-5]\d:[0-5]\d(\.\d+)?(Z|[+-]([01]\d|2[0-3]):[0-5]\d)?",
    )
});

/// isDateTime reports whether v is an xsd:dateTime. docxdriver checked the
/// pattern only, so it accepted days a month does not have (2024-02-30).
pub(crate) fn is_date_time(v: &str) -> bool {
    let matches = |v: &str| DATE_TIME_RE.as_ref().is_some_and(|re| re.matches(v));
    if !matches(v) && !(v.ends_with("T24:00:00") && matches(&v.replace("T24:", "T00:"))) {
        return false;
    }
    let (negative, rest) = match v.strip_prefix('-') {
        Some(rest) => (true, rest),
        None => (false, v),
    };
    let mut parts = rest
        .split('T')
        .next()
        .unwrap_or("")
        .split('-')
        .map(|p| p.parse::<i64>().ok());
    let (Some(Some(year)), Some(Some(month)), Some(Some(day))) =
        (parts.next(), parts.next(), parts.next())
    else {
        return true; // a year beyond int64: the pattern is all docxdriver had
    };
    day <= days_in(if negative { -year } else { year }, month)
}

/// daysIn returns the days of a month of the proleptic Gregorian calendar
/// XSD uses (year 0 is 1 BCE, a leap year).
pub(crate) fn days_in(year: i64, month: i64) -> i64 {
    match month {
        2 if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) => 29,
        2 => 28,
        4 | 6 | 9 | 11 => 30,
        _ => 31,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn simple_types() {
        let m = new_content_model();
        for (typ, v, ok) in [
            ("s:ST_OnOff", "true", true),
            ("s:ST_OnOff", "on", true),
            ("s:ST_OnOff", "yes", false),
            ("s:ST_TwipsMeasure", "1440", true),
            ("s:ST_TwipsMeasure", "1in", true),
            ("s:ST_TwipsMeasure", "-1", false),
            ("w:ST_LongHexNumber", "00A1B2C3", true),
            ("w:ST_LongHexNumber", "A1B2", false),
            ("s:ST_HexColorRGB", "FF00AA", true),
            ("s:ST_HexColorRGB", "red", false),
        ] {
            assert_eq!(m.valid(typ, v, 0), ok, "{typ} {v:?}");
        }
    }

    #[test]
    fn date_times() {
        for (v, ok) in [
            ("2026-10-19T12:00:00Z", true),
            ("2026-10-19T12:00:00", true),
            ("2026-10-19T12:00:00.25+01:30", true),
            ("2026-13-01T00:00:00Z", false),
            ("2024-02-29T00:00:00", true),
            ("2023-02-29T00:00:00", false),
            ("2024-04-31T00:00:00", false),
            ("2000-02-29T24:00:00", true),
            ("2000-02-29T24:00:01", false),
            ("1900-02-29T00:00:00", false),
            ("-0004-02-29T00:00:00", true),
            ("99999999999999999999-02-30T00:00:00", true),
            ("yesterday", false),
            ("", false),
        ] {
            assert_eq!(is_date_time(v), ok, "{v:?}");
        }
    }

    // The lexical rules docxdriver applied to XSD built-ins.
    #[test]
    fn builtins() {
        for (typ, v, ok) in [
            ("integer", "+5", true),
            ("integer", "-5", true),
            ("integer", "+-5", false),
            ("integer", "", false),
            (
                "integer",
                "123456789012345678901234567890123456789012345",
                true,
            ),
            (
                "nonNegativeInteger",
                "123456789012345678901234567890123456789012345",
                false,
            ),
            ("nonNegativeInteger", "-0", true),
            ("long", "9223372036854775808", false),
            ("unsignedLong", "18446744073709551615", true),
            ("decimal", "-.5", true),
            ("decimal", ".", false),
            ("decimal", "1.2.3", false),
            ("double", "1e400", true),
            ("double", "INF", true),
            ("double", "-INF", true),
            ("double", "NaN", true),
            ("double", "inf", false),
            ("double", "-Infinity", false),
            ("double", "+INF", false),
            ("double", "1_0", false),
            ("double", "0x10", false),
            ("double", "1.", true),
            ("double", ".e1", false),
            ("double", "", false),
            ("hexBinary", "0aF", false),
            ("hexBinary", "0aFF", true),
            ("NMTOKEN", "1:2", true),
            ("boolean", " true ", true),
            ("string", " x ", true),
        ] {
            assert_eq!(builtin_valid(typ, v), ok, "{typ} {v:?}");
        }
        assert_eq!(finite_number("1e400"), None);
        assert_eq!(finite_number("nan"), None);
        assert_eq!(finite_number("+1.5e1"), Some(15.0));
    }

    #[test]
    fn nc_names() {
        assert!(!builtin_valid("NCName", "a:b"));
        assert!(builtin_valid("NCName", "_a.b-c"));
    }
}
