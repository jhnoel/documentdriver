use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl ObjectReorderSpec {
    /// Run applies object.reorder: it resolves at and (for a shape in to)
    /// to through aliases, refuses masters, and moves the shape in paint
    /// order within its own parent through the edit layer. A move to where
    /// the shape already stands changes nothing. An anchor in another
    /// parent (or on another page) is operation_failed at to; a missing
    /// shape is not_found at at or to.
    pub fn run(&self, ws: &Rc<vsdx_edit::Workspace>, aliases: &std::collections::BTreeMap<String, String>, _arg2: &str, _arg3: Rc<dyn ids::Source>) -> std::result::Result<(String, Vec<String>, Vec<String>, String), gostd::Error> {
        todo!()
    }
}

/// reorderShapeAddr reports whether addr is a page shape address (not
/// a master shape) for the field field of object.reorder.
pub(crate) fn reorder_shape_addr(addr: &str, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
