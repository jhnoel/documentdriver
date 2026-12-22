use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Table is the grid of a DrawingML table (a:tbl), the read half that the
/// read model and the cell writes share. Each part is read on its own:
/// one that cannot be read is nil with its reason, and the others stand.
#[derive(Clone, Debug, Default)]
pub struct Table {
    /// Cols are the a:gridCol widths, in order; nil with ColsErr when one
    /// is absent or not whole EMU.
    pub cols: Vec<EMU>,
    pub cols_err: Option<gostd::Error>,
    /// Rows are the a:tr heights, in order; nil with RowsErr when one is
    /// absent or not whole EMU.
    pub rows: Vec<EMU>,
    pub rows_err: Option<gostd::Error>,
    /// Cells are the a:tc of each row, one per grid column; nil with
    /// CellsErr when the grid is inconsistent: no a:tblGrid, a row whose
    /// cell count is not the grid's column count or that holds an element
    /// other than a:tc and a:extLst, a span that is not a positive
    /// integer or reaches past the grid, or a merge flag that is not an
    /// xsd:boolean.
    pub cells: Vec<Vec<TableCell>>,
    pub cells_err: Option<gostd::Error>,
}

/// TableCell is one a:tc as stored.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct TableCell {
    /// Elem is the a:tc element; Body its a:txBody, nil when it has none.
    pub elem: Node,
    pub body: Option<Node>,
    /// GridSpan and RowSpan are @gridSpan and @rowSpan, 1 when absent
    /// (the schema default).
    pub grid_span: i64,
    pub row_span: i64,
    /// HMerge and VMerge are @hMerge and @vMerge: the cell is covered by
    /// a span of the cell to its left or above it.
    pub h_merge: bool,
    pub v_merge: bool,
}

impl TableCell {
    /// Merged reports whether the cell is merged away: covered by another
    /// cell's span (hMerge or vMerge), so its content is not shown.
    pub fn merged(self) -> bool {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrTableGrid is wrapped by Table.CellsErr: the table's grid is
    /// inconsistent.
    pub fn err_table_grid = "table grid is inconsistent"
}

/// tableURI is the a:graphicData uri suffix of a table.
pub(crate) const TABLE_URI: &str = "/table";

/// TableElem returns the a:tbl of a graphic frame whose a:graphicData
/// names a table, and whether the frame is a table at all (its uri ends in
/// /table). A table frame without an a:tbl returns (nil, true).
pub fn table_elem(frame: impl Into<Option<Node>>) -> Option<Option<Node>> {
    todo!()
}

/// ReadTable reads the grid of tbl, an a:tbl element. It walks the rows
/// and cells once and never fails: what cannot be read is left out with
/// its reason (Table's fields).
pub fn read_table(tbl: impl Into<Option<Node>>) -> Table {
    todo!()
}

/// readCells reads the a:tc of each row, checking that every row holds
/// one per grid column and that every span stays in the grid.
pub(crate) fn read_cells(rows: &[Node], ncols: i64) -> std::result::Result<Vec<Vec<TableCell>>, gostd::Error> {
    todo!()
}

/// readCell reads one a:tc's spans and merge flags.
pub(crate) fn read_cell(tc: impl Into<Option<Node>>) -> std::result::Result<TableCell, gostd::Error> {
    todo!()
}
