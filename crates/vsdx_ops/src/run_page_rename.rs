use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl PageRenameSpec {
    /// Run applies page.rename: the name read shows for the page is a
    /// no-op (NameU is kept); any other name sets Name and NameU.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// shownPageName returns the name read shows for the page at addr
/// (its stored Name), false when the page is not in the drawing's
/// page list: a rename to it writes nothing, so NameU is kept.
pub(crate) fn shown_page_name(ws: &vsdx_edit::Workspace, addr: &str) -> Option<String> {
    todo!()
}

/// renameRefusal maps a duplicate-name edit error to operation_failed.
pub(crate) fn rename_refusal(err: Option<&gostd::Error>, name: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
