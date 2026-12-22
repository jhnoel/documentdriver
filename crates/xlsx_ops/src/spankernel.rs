use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SpanMoved reports whether formula text has a 3-D reference
/// ("Jan:Mar!B2") whose span covers other sheets in order after than in
/// before (each the workbook's sheet names in tab order): a sheet moved
/// into, out of or across the span changes what it refers to, so its
/// cached value is stale. A span naming a sheet not in the workbook, and
/// one into another workbook, refers to nothing either way.
pub fn span_moved(text: &str, before: &[String], after: &[String]) -> bool {
    todo!()
}

/// spanOf is the set of sheet names (case-folded) a span from p.First to
/// p.Last covers in order, nil when an end is not in it.
pub(crate) fn span_of(p: &xlsx_formula::Prefix, order: &[String]) -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// sameSpan reports whether two spans cover the same sheets.
pub(crate) fn same_span(x: &std::collections::BTreeMap<String, bool>, y: &std::collections::BTreeMap<String, bool>) -> bool {
    todo!()
}

/// SpanMovedInSheet reports whether any cell formula of worksheet src
/// (its whole text) is SpanMoved. A byte prefilter for "!" skips a sheet
/// with no qualified reference.
pub fn span_moved_in_sheet(src: &str, before: &[String], after: &[String]) -> std::result::Result<bool, gostd::Error> {
    todo!()
}
