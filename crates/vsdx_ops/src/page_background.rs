use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// bgPage is one page in stored order with its background facts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct BgPage {
    pub(crate) addr: String,
    pub(crate) id: u32,
    pub(crate) background: bool,
    pub(crate) back: u32,
    pub(crate) has_back: bool,
}

/// bgPages lists the pages of pages.xml in stored order with their
/// Background and BackPage attributes, from the working tree.
pub(crate) fn bg_pages(ws: &vsdx_edit::Workspace) -> std::result::Result<Vec<BgPage>, gostd::Error> {
    todo!()
}

/// backPageOf reads a Page element's BackPage ID.
pub(crate) fn back_page_of(c: Node) -> Option<u32> {
    todo!()
}

/// pageOrderMixed reports whether a foreground page comes after a
/// background page in pages.
pub(crate) fn page_order_mixed(pages: &[BgPage]) -> bool {
    todo!()
}

/// checkPageOrder refuses (operation_failed at field) an op that
/// left the stored order mixed when it was not mixed before.
pub(crate) fn check_page_order(ws: &vsdx_edit::Workspace, before: &[BgPage], field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// findBg returns the page of pages at addr.
pub(crate) fn find_bg(pages: &[BgPage], addr: &str) -> Option<(BgPage, i64)> {
    todo!()
}

/// applyBackground applies page.add's or page.set's background and
/// background_page to the page at addr (docs/contract.md §3,
/// Background pages), kind first. It reports whether anything was
/// written. back is a page address, "none", or "" when not given.
pub(crate) fn apply_background(ws: &vsdx_edit::Workspace, aliases: &std::collections::BTreeMap<String, String>, addr: &str, background: Option<&bool>, back: &str) -> std::result::Result<bool, gostd::Error> {
    todo!()
}

/// byID returns the first page with stored ID id.
pub(crate) fn by_id(pages: &[BgPage], id: u32) -> Option<BgPage> {
    todo!()
}

/// moveForKind moves addr after changing its kind: a background page
/// to the end, a foreground page after the last foreground page.
pub(crate) fn move_for_kind(ws: &vsdx_edit::Workspace, addr: &str, background: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}
