use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// emptyWrappers are the lowered inline elements that hold content but
/// are none themselves: formatting and link wrappers.
// PORT: the Go variable emptyWrappers (empty_run_css.go:14); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn empty_wrappers() -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// checkEmptyRunCSS refuses a run declaration in decls, a paragraph's
/// style, when body, its lowered content, has no content.
pub(crate) fn check_empty_run_css(decls: &[htmlx::StyleDecl], body: &[Ev]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// hasContent reports whether body, lowered inline events, holds content:
/// text, or any element other than an empty formatting or link wrapper.
pub(crate) fn has_content(body: &[Ev]) -> bool {
    todo!()
}
