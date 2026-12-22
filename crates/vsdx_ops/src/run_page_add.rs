use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// pageInfo is one page in stored order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PageInfo {
    pub(crate) id: u32,
    pub(crate) name: String,
    pub(crate) name_u: String,
}

/// currentPages lists pages in stored order from the core tree.
pub(crate) fn current_pages(root: Node) -> Vec<PageInfo> {
    todo!()
}

/// duplicateName reports whether name names a page already.
pub(crate) fn duplicate_name(pages: &[PageInfo], name: &str) -> bool {
    todo!()
}

/// afterFor returns the after address for a page.add, and the page
/// the new page is moved before when it goes before the first page:
/// AddPage only appends or inserts after a page, so a page before
/// the first is appended and then reordered before at, the first page.
pub(crate) fn after_for(pages: &[PageInfo], at: &str, position: &str) -> std::result::Result<(String, String), gostd::Error> {
    todo!()
}

/// addSize returns a new page's size in inches and its print value.
pub(crate) fn add_size(s: &PageAddSpec, units: &str) -> (f64, f64, i64) {
    todo!()
}

impl PageAddSpec {
    /// Run applies page.add.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, units: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}
