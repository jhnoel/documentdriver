use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

// PORT: Go func init here.

/// checkPropRules reports the first shape data rule s breaks: a
/// prop.add name that is not [A-Za-z_][A-Za-z0-9_]*, or a date value
/// whose string is not YYYY-MM-DDThh:mm:ss. It returns false for a
/// spec it does not apply to. Chunk CC8.
pub(crate) fn check_prop_rules(s: &dyn Spec) -> Option<(String, String)> {
    todo!()
}

/// propDateString returns the date string of a plan date value
/// ({"date": "..."} as read shows it) and whether the value is one.
/// A date value whose string is not a string comes back empty with
/// true, so the caller refuses it. Chunk CC8.
pub(crate) fn prop_date_string(value: &dyn std::any::Any) -> Option<String> {
    todo!()
}

/// validPropDateText reports whether s is YYYY-MM-DDThh:mm:ss with a
/// valid calendar value and nothing else (no zone, no fraction).
/// Chunk CC8.
pub(crate) fn valid_prop_date_text(s: &str) -> bool {
    todo!()
}
