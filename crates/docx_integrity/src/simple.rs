use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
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
        todo!()
    }
}

/// rustFloat parses s as Rust's f64::from_str does: an optional sign, then
/// inf, infinity or nan in any case, or decimal digits with an optional
/// fraction and exponent. An out-of-range value is infinite, not an error.
pub(crate) fn rust_float(s: &str) -> Option<f64> {
    todo!()
}

/// isDigit reports whether c is an ASCII digit.
pub(crate) fn is_digit(c: u8) -> bool {
    todo!()
}

/// finiteNumber parses a finite number.
pub(crate) fn finite_number(s: &str) -> Option<f64> {
    todo!()
}

// PORT: the Go variable minI128 (simple.go:133); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn min_i128() -> Rc<gostd::big::Int> {
    todo!()
}

// PORT: the Go variable maxI128 (simple.go:134); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn max_i128() -> Rc<gostd::big::Int> {
    todo!()
}

/// integerIn reports whether value is an integer in [lo, hi]; nil bounds
/// stand for the 128-bit limits docxdriver parsed with. An integer outside
/// 128 bits is valid only for an unbounded type.
pub(crate) fn integer_in(value: &str, lo: Option<&gostd::big::Int>, hi: Option<&gostd::big::Int>) -> bool {
    todo!()
}

// PORT: the Go variable integerRanges (simple.go:163); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn integer_ranges() -> std::collections::BTreeMap<String, [Rc<gostd::big::Int>; 2]> {
    todo!()
}

/// builtinValid checks the lexical form of an XSD built-in type.
pub(crate) fn builtin_valid(builtin: &str, raw: &str) -> bool {
    todo!()
}

/// isHexString reports whether s consists only of hexadecimal digits.
pub(crate) fn is_hex_string(s: &str) -> bool {
    todo!()
}

/// dateTimeRE is xsd:dateTime: -?YYYY-MM-DDThh:mm:ss(.s+)?(Z|(+|-)hh:mm)?.
// PORT: the Go variable dateTimeRE (simple.go:247); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn date_time_re() -> Rc<()> {
    todo!()
}

/// isDateTime reports whether v is an xsd:dateTime. docxdriver checked the
/// pattern only, so it accepted days a month does not have (2024-02-30).
pub(crate) fn is_date_time(v: &str) -> bool {
    todo!()
}

/// daysIn returns the days of a month of the proleptic Gregorian calendar
/// XSD uses (year 0 is 1 BCE, a leap year).
pub(crate) fn days_in(year: i64, month: i64) -> i64 {
    todo!()
}
