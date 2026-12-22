use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// SetRowCells sets cells (name, V, U, F; an empty U or F removes the
    /// attribute) in the named row row of section on the shape at shape
    /// (Controls.TextPosition is section "Control", row "TextPosition"):
    /// the shape's own row when it stores one (and has not deleted it),
    /// else a new local row holding only these cells, in a section created
    /// in schema order when the shape has none, as Visio writes an
    /// instance's override of its master's row. A missing shape is an
    /// ErrNotFound error.
    pub fn set_row_cells(&self, shape: &str, section: &str, row: &str, cells: &[EditCell]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// setRowCell sets cell c in the stored row: the existing Cell's V, U
    /// and F, or a new Cell at the end of the row's Cell slot.
    pub(crate) fn set_row_cell(&self, part: &str, h: &ooxml_edit::Handle, row: Node, c: &EditCell) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
