use crate::*;
use gostd::fmt::Q;
use gostd::{strconv, strings};

gostd::sentinel! {
    /// ErrSchema is returned for a value outside the schema type of the
    /// attribute it would be written to.
    pub fn err_schema = "value outside the schema"
}

/// CheckAttr checks v against the schema type of attribute attr of complex
/// type ctype. An attribute the tables do not hold is a programming error
/// and fails too, so that a codec never writes an attribute unchecked.
pub fn check_attr(ctype: &str, attr: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    match attr_type(ctype, attr) {
        Some(t) => check_value(t, v),
        None => Err(gostd::errorf!("schema: {ctype}@{attr} is not tabulated")),
    }
}

/// CheckValue checks v against simple type typ (or an xsd: built-in). The
/// error wraps ErrSchema and says what the type allows: a few of its
/// values, or its bounds. It does not name the type, which an agent does
/// not know.
pub fn check_value(typ: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    match check(typ, v) {
        Some(why) => Err(gostd::errorf!(wrap err_schema(); "{}: {why}", Q(v))),
        None => Ok(()),
    }
}

/// check returns why v is not of type typ, or None when it is.
pub(crate) fn check(typ: &str, v: &str) -> Option<String> {
    if typ.starts_with("xsd:") {
        return check_builtin(typ, v, 0);
    }
    let Some(st) = simple_type(typ) else {
        return Some("type not tabulated".to_string());
    };
    if !st.list.is_empty() {
        return strings::fields_seq(v)
            .find_map(|item| Some(format!("item {}: {}", Q(item), check(st.list, item)?)));
    }
    if !st.union.is_empty() {
        let whys: Option<Vec<String>> = st.union.iter().map(|m| check(m, v)).collect();
        return whys.map(|w| w.join("; or "));
    }
    if let Some(why) = check_builtin(st.base, v, st.length) {
        return Some(why);
    }
    if !st.enum_.is_empty() {
        if st.enum_.contains(&v) {
            return None;
        }
        return Some(format!("want one of {}", list_some(st.enum_)));
    }
    if st.has_min || st.has_max {
        let n = strconv::parse_int_value(v, 10, 64).0; // check_builtin accepted an integer
        if st.has_min && n < st.min || st.has_max && n > st.max {
            return Some(format!("want {}", bounds(st)));
        }
    }
    if let Some(p) = st
        .patterns
        .iter()
        .find(|p| pattern_matches(p, v) != Some(true))
    {
        return Some(format!("want the pattern {p}"));
    }
    let n = v.chars().count() as i64;
    if st.min_len > 0 && n < st.min_len || st.max_len > 0 && n > st.max_len {
        return Some(format!("want {} to {} characters", st.min_len, st.max_len));
    }
    if st.length > 0 && st.base != "xsd:hexBinary" && n != st.length {
        return Some(format!("want {} characters", st.length));
    }
    None
}

/// bounds describes the integer bounds of a simple type.
pub(crate) fn bounds(st: &Simple) -> String {
    if st.has_min && st.has_max {
        format!("an integer from {} to {}", st.min, st.max)
    } else if st.has_min {
        format!("an integer of at least {}", st.min)
    } else {
        format!("an integer of at most {}", st.max)
    }
}

/// ListSome lists up to eight values, then how many there are.
pub fn list_some(vals: &[&str]) -> String {
    if vals.len() <= 8 {
        return vals.join(", ");
    }
    format!("{}, ... ({} values)", vals[..6].join(", "), vals.len())
}

/// intRanges are the bounds of the XSD integer built-ins.
pub(crate) static INT_RANGES: &[(&str, [i64; 2])] = &[
    ("xsd:byte", [-128, 127]),
    ("xsd:int", [-2147483648, 2147483647]),
    ("xsd:integer", [-9223372036854775808, 9223372036854775807]),
    ("xsd:long", [-9223372036854775808, 9223372036854775807]),
    ("xsd:nonNegativeInteger", [0, 9223372036854775807]),
    ("xsd:positiveInteger", [1, 9223372036854775807]),
    ("xsd:short", [-32768, 32767]),
    ("xsd:unsignedByte", [0, 255]),
    ("xsd:unsignedInt", [0, 4294967295]),
    ("xsd:unsignedLong", [0, 9223372036854775807]),
    ("xsd:unsignedShort", [0, 65535]),
];

/// int_range returns the least and the greatest value of an XSD integer
/// built-in, None for any other type.
pub fn int_range(typ: &str) -> Option<[i64; 2]> {
    lookup(INT_RANGES, typ).copied()
}

/// type_bounds returns the least and the greatest whole number simple type typ
/// holds: of the first member of a union that has some; None for a type that
/// holds no whole number.
pub fn type_bounds(typ: &str) -> Option<[i64; 2]> {
    if let Some(range) = int_range(typ) {
        return Some(range);
    }
    let st = simple_type(typ)?;
    let mut members = st.union.iter();
    if let Some(range) = members.find_map(|m| type_bounds(m)) {
        return Some(range);
    }
    let base = type_bounds(st.base);
    let [low, high] = base.unwrap_or([i64::MIN, i64::MAX]);
    if base.is_none() && !(st.has_min && st.has_max) {
        return None;
    }
    Some([
        if st.has_min { st.min } else { low },
        if st.has_max { st.max } else { high },
    ])
}

/// checkBuiltin checks the lexical form of an XSD built-in; types without
/// a restricted form (strings, tokens) accept anything. length is the
/// hexBinary length facet in octets.
pub(crate) fn check_builtin(typ: &str, v: &str, length: i64) -> Option<String> {
    if let Some([min, max]) = int_range(typ) {
        let ok = strconv::parse_int(v, 10, 64).is_ok_and(|n| (min..=max).contains(&n));
        return (!ok).then(|| format!("want an integer from {min} to {max}"));
    }
    let hex = || v.bytes().all(|c| c.is_ascii_hexdigit());
    let why = match typ {
        "xsd:boolean" if !matches!(v, "true" | "false" | "1" | "0") => "want true, false, 1 or 0",
        "xsd:double" | "xsd:float" | "xsd:decimal" if strconv::parse_float(v, 64).is_err() => {
            "want a number"
        }
        "xsd:hexBinary" if length > 0 && (v.len() as i64 != 2 * length || !hex()) => {
            return Some(format!("want {} hex digits", 2 * length));
        }
        "xsd:hexBinary" if !v.len().is_multiple_of(2) || !hex() => {
            "want an even number of hex digits"
        }
        _ => return None,
    };
    Some(why.to_string())
}
