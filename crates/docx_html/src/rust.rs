use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// errorf returns an error formatted from format and args.
pub(crate) fn errorf(msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// rustDebugString approximates Rust's {:?} for a str: quoted, with
/// backslash, quote, \t, \r, \n and \0 escaped and other control characters
/// written as \u{…}. Rust also escapes some non-control unprintables; those
/// are not reproduced.
pub(crate) fn rust_debug_string(s: &str) -> String {
    todo!()
}

/// parseU32 is str::parse::<u32>: an optional '+' then ASCII digits, no
/// overflow.
pub(crate) fn parse_u32(s: &str) -> Option<u32> {
    todo!()
}

/// parseHexU32 is u32::from_str_radix(s, 16), which also takes a '+'.
pub(crate) fn parse_hex_u32(s: &str) -> Option<u32> {
    todo!()
}

/// parseF64 is str::parse::<f64>: decimal (optionally signed, with an
/// exponent), inf, infinity or nan in any case. Out-of-range values become
/// infinities rather than errors; hex floats and underscores are rejected.
pub(crate) fn parse_f64(s: &str) -> Option<f64> {
    todo!()
}
