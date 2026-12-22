use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl ObjectDeleteSpec {
    /// Run implements object.delete: it deletes the shape at At with its
    /// children, every Connect row naming them, and the glue formulas of
    /// surviving connectors glued to them, keeping each freed cell's V.
    /// Changed: the freed connectors' addresses. Deleted: the deleted
    /// shapes' addresses. A master shape and a stencil are refused with
    /// operation_failed at at; a missing shape is not_found at at; an
    /// unreadable page part is unreadable_target.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}
