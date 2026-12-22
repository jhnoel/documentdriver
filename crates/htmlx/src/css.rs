use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrQuotedName is returned by QuotedName for a value that is not one
    /// quoted CSS string.
    pub fn err_quoted_name = "want one quoted name"
}

/// QuotedName reads a CSS value that is exactly one quoted string, in
/// single or double quotes, with backslash escapes ("\'" is a quote; a
/// backslash before any other byte keeps that byte): the form pptx and
/// vsdx write font-family in ('Calibri', 'O\'Neil'). Anything before or
/// after the closing quote is ErrQuotedName. It does not trim spaces.
pub fn quoted_name(v: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// Measure reads a CSS number with the unit suffix unit ("pt", "%", ""):
/// decimal digits with at most one point and at least one digit, a
/// leading minus only when neg; no exponent, no plus sign, no spaces. ok
/// is false for anything else and for a value that does not fit a
/// float64.
pub fn measure(v: &str, unit: &str, neg: bool) -> Option<f64> {
    todo!()
}
