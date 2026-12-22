use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// range.format's rules (designer-owned).
// PORT: the Go variable rangeFormatRules (rules_range_format.go:11); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn range_format_rules() -> Vec<Rule> {
    todo!()
}

/// The alignment values: ST_HorizontalAlignment and ST_VerticalAlignment
/// (checked against schema.Enum by TestAlignValues).
pub(crate) static ALIGN_VALUES: &'static [&'static str] = &[
    "general",
    "left",
    "center",
    "right",
    "fill",
    "justify",
    "centerContinuous",
    "distributed",
];

pub(crate) static VALIGN_VALUES: &'static [&'static str] = &["top", "center", "bottom", "justify", "distributed"];

/// oneOf reports whether s equals any value in vs.
pub(crate) fn one_of(s: &str, vs: &[String]) -> bool {
    todo!()
}

/// isRGB reports whether s is six hex digits, an RRGGBB color.
pub(crate) fn is_rgb(s: &str) -> bool {
    todo!()
}
