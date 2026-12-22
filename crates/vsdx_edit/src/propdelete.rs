use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// DeleteProp deletes the effective shape data row row of the shape at
    /// shape: a row the master does not define is removed, a row the master
    /// defines is replaced locally by a Del row (the local cells go) so the
    /// shape stops inheriting it. A row that is already gone is an
    /// ErrNotFound error, as is a missing shape. A Property section this
    /// plan created that the removal leaves empty goes too (madeEmpty).
    pub fn delete_prop(&self, shape: &str, row: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// masterDefinesRow reports whether the master shape of the shape
    /// shapeNode defines the Property row row, as PropState resolves it: the
    /// master shape's own row, not one it deletes.
    pub(crate) fn master_defines_row(&self, shape_node: impl Into<Option<Node>>, row: &str) -> bool {
        todo!()
    }
}

/// propDelFragment returns the deletion Row of row as XML: a Row named
/// row with Del="1" and no cells, as Visio writes a hidden master row.
pub(crate) fn prop_del_fragment(row: &str) -> String {
    todo!()
}
