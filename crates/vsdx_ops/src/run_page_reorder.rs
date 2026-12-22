use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl PageReorderSpec {
    /// Run applies page.reorder: it resolves at and to through aliases
    /// and moves the page in pages.xml order through the edit layer. A
    /// move to where the page already stands (including to itself)
    /// changes nothing. A missing page is not_found at at or to.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}
