use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// ReorderPage moves the page at before or after the page at to in
    /// pages.xml order (position "before" or "after"): the Page element
    /// moves, its ID, part, relationship and bytes do not. It returns
    /// whether the page moved: a move to where the page already stands
    /// (including to itself) changes and declares nothing. A page the
    /// drawing does not have is an ErrNotFound error, and a pages part
    /// that cannot be read is an Unreadable error. Chunk PGR.
    pub fn reorder_page(&self, at: &str, to: &str, position: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// pageElems returns the dup-th Page elements named by a and b in
/// root (the root's Page children, in stored order), either of which
/// may be nil. It walks the children once and stops at the second
/// match, so it holds no list of the pages.
pub(crate) fn page_elems(root: Node, a: &vsdx_vsd::Address, b: &vsdx_vsd::Address) -> (Node, Node) {
    todo!()
}

/// movePageEntry moves the entry of a in pages to its new place
/// relative to the entry of b (before or after, as position says),
/// in the slice the workspace keeps in pages.xml order. It shifts
/// entries in place, allocating nothing.
pub(crate) fn move_page_entry(pages: &mut [vsdx_doc::PageEntry], a: &vsdx_vsd::Address, b: &vsdx_vsd::Address, position: &str) {
    todo!()
}

/// pageEntryIndexes returns the indexes in pages of the dup-th
/// entries named by a and b, either of which may be -1. It walks
/// the slice once, counting duplicates of each ID separately.
pub(crate) fn page_entry_indexes(pages: &[vsdx_doc::PageEntry], a: &vsdx_vsd::Address, b: &vsdx_vsd::Address) -> (i64, i64) {
    todo!()
}
