use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrAlternateContent is a span end inside an mc:AlternateContent:
    /// splitting its effective branch alone would make the branches
    /// disagree.
    pub fn err_alternate_content = "span: a span end falls inside an mc:AlternateContent"
}

gostd::sentinel! {
    /// ErrNestedLeaf is a span end inside a text leaf that is not a direct
    /// child of its run.
    pub fn err_nested_leaf = "span: a span end falls inside text nested below its run"
}

gostd::sentinel! {
    /// ErrUnknown is a span end inside an element the taxonomy does not
    /// name (model.KindUnknown): splitting below it would rewrite content
    /// the engine cannot vouch for, so it is preserved and the span
    /// refused.
    pub fn err_unknown = "span: a span end falls inside an element the engine does not know"
}

gostd::sentinel! {
    /// ErrRunOrder is a span end in a run whose w:rPr is not its first
    /// child, on the side the split would leave without it.
    pub fn err_run_order = "span: a span end splits a run whose properties follow its content"
}

/// Isolated is a span whose ends are element boundaries.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Isolated {
    pub span: Span,
    /// Units are the maximal elements wholly inside the span, in document
    /// order: runs, wrappers (revision wrappers, hyperlinks, fields,
    /// content controls) whose content is all inside, paragraph-level
    /// objects, and the zero-width markers between the first and the last
    /// character (never those before the first or after the last, which
    /// stay outside). Units may have different parents where the span
    /// crosses a wrapper's edge. Empty for an empty span.
    pub units: Vec<Node>,
}

/// Isolate makes span s of paragraph s.Para whole elements: the run (and
/// text leaf) holding each end is split there, with its run properties
/// copied, through h, a handle on the paragraph (internal/docx/edit
/// Workspace.Target), which declares the change. An end between two run
/// children splits the run there; markers between the end's characters and
/// the next go to the outside. An empty span splits at its point and has no
/// units. Text, views and formatting are unchanged: every character keeps
/// its run properties and wrappers, and every marker its place.
///
/// ids, when given, allocates revision ids: a split run whose properties
/// record a pending format change (w:rPrChange) gives the copy in its new
/// half a fresh id, so the two records do not share one. Without it the
/// copy keeps the id.
pub fn isolate(h: &ooxml_edit::Handle, s: Span, ids: &[Rc<dyn Fn() -> std::result::Result<String, gostd::Error>>]) -> std::result::Result<Isolated, gostd::Error> {
    todo!()
}

/// cut makes all-view offset off a run boundary. end says which side is
/// the span's inside: the characters before off (an end) or after it (a
/// start); markers at off go to the other side.
/// With dry set it only checks that the split is possible.
pub(crate) fn cut(h: &ooxml_edit::Handle, ids: Option<&mut dyn FnMut() -> std::result::Result<String, gostd::Error>>, p: Node, off: i64, end: bool, dry: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isRPr reports whether n is a run properties element.
pub(crate) fn is_r_pr(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// splittable checks that splitting run before child index at rewrites
/// only known content: no element the taxonomy does not name encloses the
/// run (below the paragraph), and the run's properties, if any, come before
/// at so both halves keep them.
pub(crate) fn splittable(run: Node, p: Node, at: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// runChild returns the child of run that holds leaf.
pub(crate) fn run_child(run: Node, leaf: Node) -> Option<Node> {
    todo!()
}

/// inAlternate reports whether an mc:AlternateContent lies on the path
/// from n up to (not including) top.
pub(crate) fn in_alternate(n: Node, top: Node) -> bool {
    todo!()
}

/// splitAround splits leaf s's run right after the run child holding it
/// (after) or right before it, when the run holds other content on that
/// side. A leaf outside any run (an equation) is already a boundary.
pub(crate) fn split_around(h: &ooxml_edit::Handle, ids: Option<&mut dyn FnMut() -> std::result::Result<String, gostd::Error>>, p: Node, s: &docx_model::Segment, after: bool, dry: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// splitInside splits text leaf s at all-view offset off, then its run
/// between the halves. A leaf outside a run is stray, with no offsets
/// (model.BuildSegments), or a one-character equation: never split.
pub(crate) fn split_inside(h: &ooxml_edit::Handle, ids: Option<&mut dyn FnMut() -> std::result::Result<String, gostd::Error>>, p: Node, s: &docx_model::Segment, off: i64, dry: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// preserveSpace marks a text half whose text starts or ends with white
/// space xml:space="preserve", as Word needs to keep it.
pub(crate) fn preserve_space(h: &ooxml_edit::Handle, t: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// mixed refuses a span that would cut an element the engine may not
/// split (an mc:AlternateContent or an unknown element) into an inside and
/// an outside part. Run splits create siblings, so this holds before and
/// after them.
pub(crate) fn mixed(p: &Para, s: Span) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// HoldsStray reports whether a stray segment of p (content read does not
/// show, model.ShownStray) stands between two characters of span s: a
/// text operation never takes it in (ruling B89).
pub fn holds_stray(p: &Para, s: Span) -> bool {
    todo!()
}

/// unitsOf returns the maximal elements wholly inside span s of an isolated
/// paragraph.
pub(crate) fn units_of(p: &Para, s: Span) -> std::result::Result<Vec<Node>, gostd::Error> {
    todo!()
}

/// renumberCopy gives the pending format change in run's properties (a
/// copy a split made) a fresh revision id from ids, when ids is set.
pub(crate) fn renumber_copy(h: &ooxml_edit::Handle, ids: Option<&mut dyn FnMut() -> std::result::Result<String, gostd::Error>>, run: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}
