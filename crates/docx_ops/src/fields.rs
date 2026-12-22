use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// expandSimpleFields rewrites each w:fldSimple in container c (a
/// paragraph or a wrapper in it, held by h) as the equivalent complex
/// field runs (headers.rs expand_simple_fields): a tracked deletion holds
/// runs, so a deleted field is those runs, and accepting leaves no empty
/// w:fldSimple behind for Word to recompute. The result runs are moved,
/// not copied; the field's first run's properties are copied to the new
/// runs.
pub(crate) fn expand_simple_fields(h: &ooxml_edit::Handle, c: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// expandSimpleField rewrites one w:fldSimple as complex field runs.
pub(crate) fn expand_simple_field(h: &ooxml_edit::Handle, fs: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
