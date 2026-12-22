use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Plan {
    /// CanonicalJSON is the plan's canonical JSON: keys sorted, nulls left
    /// out, values normalised, Points as an integer when whole, SignedPoints
    /// and other floats as formatFloat writes them, no HTML or U+2028/U+2029
    /// escaping. Its hash seeds the ids an apply makes, so a change to these
    /// bytes changes the ids of every output. The plan must come from
    /// ParsePlan or NewPlan.
    pub fn canonical_json(&self) -> String {
        todo!()
    }
}

/// writeCanonical writes v compactly, object members sorted by key.
pub(crate) fn write_canonical(b: &mut String, v: &Value) {
    todo!()
}

/// writeString quotes s, escaping only '"', '\\' and control
/// characters are escaped.
pub(crate) fn write_string(b: &mut String, s: &str) {
    todo!()
}

/// encoder is implemented by plan types with their own wire form.
pub(crate) trait Encoder {
    fn encode_json(&self) -> Rc<Value>;
}

/// fieldInfo describes one struct field's wire form.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FieldInfo {
    pub(crate) index: i64,
    pub(crate) name: String,
    /// pointer, or a default tag
    pub(crate) optional: bool,
    /// skip_serializing_if: left out of the output when zero
    pub(crate) omitzero: bool,
}

/// fieldsOf returns the JSON wire fields of struct type t.
pub(crate) fn fields_of(t: &'static str) -> Vec<FieldInfo> {
    todo!()
}

/// encodeValue builds the wire form of rv: struct fields in any order
/// (the canonical writer sorts them), nil pointers left out.
pub(crate) fn encode_value(rv: ()) -> Rc<Value> {
    todo!()
}

/// encodeStruct returns the wire object for struct value rv.
pub(crate) fn encode_struct(rv: ()) -> Rc<Value> {
    todo!()
}

/// formatFloat formats a finite float64 for CanonicalJSON: the shortest round-trip digits, positional when the
/// decimal exponent is in -5..=15 (whole values end in ".0"), otherwise
/// scientific with an explicit exponent sign ("1e+16", "1.5e-7").
pub(crate) fn format_float(f: f64) -> String {
    todo!()
}
