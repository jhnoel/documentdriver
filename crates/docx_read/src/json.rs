use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Object is a JSON object. Its keys are written in sorted (byte) order.
pub type Object = std::collections::BTreeMap<String, Rc<dyn std::any::Any>>;

/// Encode writes v as JSON, pretty-printed with two-space indents or
/// compact. v may hold nil, bool,
/// string, the integer types, []any, []Object, []string and Object.
/// Strings escape only '"', '\\' and control characters (\b, \f, \n, \r,
/// \t, else \u00xx with lowercase hex); everything else is written as is.
pub fn encode(v: &dyn std::any::Any, pretty: bool) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// encode writes v as JSON to builder b, reporting unsupported types.
pub(crate) fn encode_(b: &mut String, v: &dyn std::any::Any, pretty: bool, depth: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// newline writes a newline and depth indent to builder b.
pub(crate) fn newline(b: &mut String, depth: i64) {
    todo!()
}

/// encodeArray writes items as a JSON array, reporting an encoding error.
pub(crate) fn encode_array(b: &mut String, items: &[Rc<dyn std::any::Any>], pretty: bool, depth: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// encodeObject writes object members sorted by key as JSON, reporting errors.
pub(crate) fn encode_object(b: &mut String, o: &std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, pretty: bool, depth: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

pub(crate) const HEX_DIGITS: &str = "0123456789abcdef";

/// writeString writes s as a quoted JSON string to builder b.
pub(crate) fn write_string(b: &mut String, s: &str) {
    todo!()
}
