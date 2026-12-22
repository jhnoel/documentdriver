use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrTableUnreadable: the table's grid is inconsistent
    /// (derive.ErrTableGrid), so which cell an address names is not known.
    pub fn err_table_unreadable = "the table cannot be read"
}

gostd::sentinel! {
    /// ErrMergedCell: the cell is covered by another cell's span.
    pub fn err_merged_cell = "the cell is merged into another"
}

gostd::sentinel! {
    /// ErrNoCellBody: the cell has no a:txBody.
    pub fn err_no_cell_body = "the cell has no text body"
}

/// cellBodyType is the complex type of a table cell's a:txBody.
pub(crate) const CELL_BODY_TYPE: &str = "a:CT_TextBody";

/// isCellBody reports whether e is a table cell's a:txBody.
pub(crate) fn is_cell_body(e: impl Into<Option<Node>>) -> bool {
    todo!()
}

impl Workspace {
    /// TableCell resolves the cell at row and col (1-based; a row holds one
    /// cell per grid column, so col is the grid column) of the table frame at
    /// ref and returns a Handle on its text body in every branch. It declares
    /// the frame, in every branch, as a target of the plan, so the cell's
    /// content may change; the Handle's elements are the cells' a:txBody,
    /// which TextBody returns and ReplaceParagraphs writes. It fails with
    /// ErrNoObject for an object that is not a table or a cell outside the
    /// grid, ErrTableUnreadable for a table whose grid is inconsistent,
    /// ErrMergedCell for a cell another cell's span covers and ErrNoCellBody
    /// for a cell without a text body; every branch must have the cell.
    pub fn table_cell(self: &Rc<Self>, ref_: &Ref, row: i64, col: i64) -> std::result::Result<Rc<Handle>, gostd::Error> {
        todo!()
    }
}

/// cols returns the number of cells in a table's rows, 0 for none.
pub(crate) fn cols(g: &pptx_derive::Table) -> i64 {
    todo!()
}
