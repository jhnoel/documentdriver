use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// renumberPageLayers writes want as the layers of page, renumbered:
/// the layer at place i of want gets index i (a kept layer moves from
/// its stored index, a new layer takes its place), the Layer rows are
/// stored in that order, removed layers are deleted, and every
/// membership of the page that names a renumbered or deleted layer is
/// rewritten (renumberMembers). Every refusal is found before anything
/// is written.
pub(crate) fn renumber_page_layers(ws: &vsdx_edit::Workspace, r: &vsdx_inherit::Resolver, page: &str, st: &PageLayerState, want: &[LayerSpec], by_index: &std::collections::BTreeMap<i64, i64>, removed: &[vsdx_inherit::Layer]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// memberWrite is one LayerMember value to store on a shape.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct MemberWrite {
    pub(crate) addr: String,
    pub(crate) value: String,
}

/// memberRewrites returns the LayerMember values that keep every
/// object of page on the same layers when the layers' indices change
/// as to says (stored index -> new index) and the layers in gone are
/// deleted: each index token is mapped, a token of a deleted layer is
/// dropped, and other tokens are kept. Only objects whose value
/// changes are listed. Refused at layers, operation_failed, and
/// checked over the whole page before any write: an object naming an
/// index with no layer row that is below below (renumbering would
/// make it name another layer); objects whose membership comes from
/// their master (rewriting it would store it on each object, pinning
/// an inherited value; up to ten named); an object's own LayerMember
/// bound to a formula (the formula refusal form); a container, list or
/// callout (shapeRefusal).
pub(crate) fn member_rewrites(ws: &vsdx_edit::Workspace, r: &vsdx_inherit::Resolver, page: &str, to: &std::collections::BTreeMap<i64, i64>, gone: &std::collections::BTreeMap<i64, bool>, below: i64) -> std::result::Result<Vec<MemberWrite>, gostd::Error> {
    todo!()
}

/// renumberedMember returns the LayerMember value v with each index
/// token mapped through to, the tokens of layers in gone dropped and
/// other tokens kept, ";"-joined, and whether it differs from v's
/// tokens. Dangling is the first index token that names no layer (in
/// neither to nor gone), -1 when there is none.
pub(crate) fn renumbered_member(v: &str, to: &std::collections::BTreeMap<i64, i64>, gone: &std::collections::BTreeMap<i64, bool>) -> (String, bool, i64) {
    todo!()
}

/// writeMembers stores each write's value as its shape's own
/// LayerMember.
pub(crate) fn write_members(ws: &vsdx_edit::Workspace, writes: &[MemberWrite]) -> std::result::Result<(), gostd::Error> {
    todo!()
}
