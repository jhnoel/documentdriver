use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrSchema is returned for a value outside the schema type of the
    /// attribute it would be written to.
    pub fn err_schema = "value outside the schema"
}

/// CheckAttr checks v against the schema type of attribute attr of complex
/// type ctype. An attribute the tables do not hold is a programming error
/// and fails too, so that a codec never writes an attribute unchecked.
pub fn check_attr(ctype: &str, attr: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// CheckValue checks v against simple type typ (or an xsd: built-in). The
/// error wraps ErrSchema and says what the type allows: a few of its
/// values, or its bounds.
pub fn check_value(typ: &str, v: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// check returns why v is not of type typ, "" when it is.
pub(crate) fn check(typ: &str, v: &str) -> &'static str {
    todo!()
}

/// bounds describes the integer bounds of a simple type.
pub(crate) fn bounds(st: &Simple) -> &'static str {
    todo!()
}

/// ListSome lists up to eight values, then how many there are.
pub fn list_some(vals: &[&'static str]) -> &'static str {
    todo!()
}

/// intRanges are the bounds of the XSD integer built-ins.
pub(crate) static INT_RANGES: &'static [(&'static str, [i64; 2])] = &[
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

/// checkBuiltin checks the lexical form of an XSD built-in; types without
/// a restricted form (strings, tokens) accept anything. length is the
/// hexBinary length facet in octets.
pub(crate) fn check_builtin(typ: &str, v: &str, length: i64) -> &'static str {
    todo!()
}

// PORT: the Go variable patternMu (values.go:159); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn pattern_mu() -> () {
    todo!()
}

// PORT: the Go variable patterns (values.go:160); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn patterns() -> &'static [(&'static str, Rc<()>)] {
    todo!()
}

/// pattern compiles an XSD pattern (implicitly anchored). The generator
/// checked that every tabulated pattern compiles.
pub(crate) fn pattern(p: &str) -> Rc<()> {
    todo!()
}
