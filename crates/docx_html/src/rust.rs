//! Helpers that reproduce Rust standard-library semantics as the Go tree
//! has them (str::parse, and {:?} of a str), so messages and accepted
//! values are its own.

use gostd::{strconv, unicode};
use std::fmt::Write;

/// rustDebugString approximates Rust's {:?} for a str: quoted, with
/// backslash, quote, \t, \r, \n and \0 escaped and other control characters
/// written as \u{…}. Rust also escapes some non-control unprintables; those
/// are not reproduced.
pub(crate) fn rust_debug_string(s: &str) -> String {
    let mut b = String::with_capacity(s.len() + 2);
    b.push('"');
    for r in s.chars() {
        match r {
            '"' => b.push_str("\\\""),
            '\\' => b.push_str("\\\\"),
            '\n' => b.push_str("\\n"),
            '\r' => b.push_str("\\r"),
            '\t' => b.push_str("\\t"),
            '\0' => b.push_str("\\0"),
            _ if unicode::is_control(r) => {
                // Writing to a String cannot fail.
                let _ = write!(b, "\\u{{{:x}}}", u32::from(r));
            }
            _ => b.push(r),
        }
    }
    b.push('"');
    b
}

/// parseU32 is str::parse::<u32>: an optional '+' then ASCII digits, no
/// overflow.
pub(crate) fn parse_u32(s: &str) -> Option<u32> {
    let s = s.strip_prefix('+').unwrap_or(s);
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_digit()) {
        return None;
    }
    s.parse().ok()
}

/// parseHexU32 is u32::from_str_radix(s, 16), which also takes a '+'.
pub(crate) fn parse_hex_u32(s: &str) -> Option<u32> {
    let s = s.strip_prefix('+').unwrap_or(s);
    if s.is_empty() || !s.bytes().all(|c| c.is_ascii_hexdigit()) {
        return None;
    }
    u32::from_str_radix(s, 16).ok()
}

/// parseF64 is str::parse::<f64>: decimal (optionally signed, with an
/// exponent), inf, infinity or nan in any case. Out-of-range values become
/// infinities rather than errors; hex floats and underscores are rejected.
pub(crate) fn parse_f64(s: &str) -> Option<f64> {
    if s.is_empty() || s.contains(['x', 'X', '_', ' ', '\t', '\n']) {
        return None;
    }
    match strconv::parse_float_value(s, 64) {
        (v, None) => Some(v),
        (v, Some(err)) if err.is(&strconv::err_range()) => Some(v),
        _ => None,
    }
}
