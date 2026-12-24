use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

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
    e.into().is_some_and(|e| {
        pptx_derive::is(e, pptx_derive::DML, "txBody")
            && pptx_derive::is(e.parent(), pptx_derive::DML, "tc")
    })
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
    pub fn table_cell(
        self: &Rc<Self>,
        ref_: &Ref,
        row: i64,
        col: i64,
    ) -> std::result::Result<Rc<Handle>, gostd::Error> {
        let e = self.find(&ref_.part, &ref_.id, ref_.ord)?;
        let br = counterparts(e).map_err(|err| gostd::errorf!(wrap err; "{ref_}: {err}"))?;
        let handle = self.cell_handle(ref_, &cell_grids(ref_, &br)?, (row, col))?;
        self.core.target(&ref_.part, &ref_.string(), &br);
        Ok(handle)
    }

    /// cell_handle returns a Handle on the text body of the cell at row and
    /// column of the table at ref, whose grid in each branch is in grids. It
    /// declares nothing.
    pub(crate) fn cell_handle(
        self: &Rc<Self>,
        ref_: &Ref,
        grids: &[pptx_derive::Table],
        (row, col): (i64, i64),
    ) -> std::result::Result<Rc<Handle>, gostd::Error> {
        let label = format!("{ref_}/row:{row}/cell:{col}");
        let mut bodies = Vec::with_capacity(grids.len());
        for g in grids {
            if row < 1
                || row > g.cells.len() as i64
                || col < 1
                || col > g.cells[(row - 1) as usize].len() as i64
            {
                gostd::bail!(wrap err_no_object(); "{}: {ref_} has {} rows of {} cells; there is no row {row} cell {col}", err_no_object(), g.cells.len(), cols(g));
            }
            let c = g.cells[(row - 1) as usize][(col - 1) as usize];
            if c.merged() {
                gostd::bail!(wrap err_merged_cell(); "{}: {ref_} row {row} cell {col} is covered by another cell's span (merged); write the cell that spans it", err_merged_cell());
            }
            let Some(body) = c.body else {
                gostd::bail!(wrap err_no_cell_body(); "{}: {ref_} row {row} cell {col}", err_no_cell_body());
            };
            bodies.push(body);
        }
        let handle = self.core.peek(&ref_.part, &label, &bodies);
        Ok(Rc::new(Handle {
            handle,
            w: self.clone(),
            ref_: ref_.clone(),
            cell: true,
        }))
    }
}

/// cell_grids reads the grid of the table at ref in each of its branches:
/// err_no_object when one is no table, err_table_unreadable when its cells
/// cannot be told.
pub(crate) fn cell_grids(
    ref_: &Ref,
    branches: &[Node],
) -> std::result::Result<Vec<pptx_derive::Table>, gostd::Error> {
    let mut grids = Vec::with_capacity(branches.len());
    for &b in branches {
        let tbl = match frame_table(b) {
            None => {
                gostd::bail!(wrap err_no_object(); "{}: {ref_} is not a table, so it has no cells", err_no_object())
            }
            Some(None) => {
                gostd::bail!(wrap err_table_unreadable(); "{}: {ref_}: the frame has no a:tbl", err_table_unreadable())
            }
            Some(Some(tbl)) => tbl,
        };
        let g = pptx_derive::read_table(tbl);
        if let Some(err) = &g.cells_err {
            gostd::bail!(wrap err_table_unreadable(), err; "{}: {ref_}: {err}", err_table_unreadable());
        }
        grids.push(g);
    }
    Ok(grids)
}

/// cols returns the number of cells in a table's rows, 0 for none.
pub(crate) fn cols(g: &pptx_derive::Table) -> i64 {
    g.cells.first().map_or(0, |row| row.len() as i64)
}
