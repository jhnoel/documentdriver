use crate::*;
use gostd::errorf;
use ooxml_tree::Node;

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
        self.h_merge || self.v_merge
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
    let gd = path(frame, DML, &["graphic", "graphicData"])?;
    attr_or_empty(gd, "uri")
        .ends_with(TABLE_URI)
        .then(|| child(gd, DML, "tbl"))
}

/// ReadTable reads the grid of tbl, an a:tbl element. It walks the rows
/// and cells once and never fails: what cannot be read is left out with
/// its reason (Table's fields).
pub fn read_table(tbl: impl Into<Option<Node>>) -> Table {
    /// Reads attribute attr of each element: the widths or heights, or the
    /// first error.
    fn sizes(els: &[Node], attr: &str) -> (Vec<EMU>, Option<gostd::Error>) {
        match els.iter().map(|&e| attr_emu(e, attr)).collect() {
            Ok(v) => (v, None),
            Err(e) => (Vec::new(), Some(e)),
        }
    }
    let tbl = tbl.into();
    let mut t = Table::default();
    let named = |n: Node, local: &str| -> Vec<Node> {
        n.elements_seq().filter(|&c| is(c, DML, local)).collect()
    };
    let grid = child(tbl, DML, "tblGrid").map(|g| named(g, "gridCol"));
    match &grid {
        None => t.cols_err = Some(errorf!("no a:tblGrid")),
        Some(cols) => (t.cols, t.cols_err) = sizes(cols, "w"),
    }
    let rows = tbl.map(|tbl| named(tbl, "tr")).unwrap_or_default();
    (t.rows, t.rows_err) = sizes(&rows, "h");
    let e = err_table_grid();
    let Some(cols) = grid else {
        t.cells_err = Some(errorf!(wrap e; "{e}: no a:tblGrid"));
        return t;
    };
    match read_cells(&rows, cols.len() as i64) {
        Ok(cells) => t.cells = cells,
        Err(err) => t.cells_err = Some(errorf!(wrap e, err; "{e}: {err}")),
    }
    t
}

/// readCells reads the a:tc of each row, checking that every row holds
/// one per grid column and that every span stays in the grid.
pub(crate) fn read_cells(
    rows: &[Node],
    ncols: i64,
) -> std::result::Result<Vec<Vec<TableCell>>, gostd::Error> {
    let mut out = Vec::with_capacity(rows.len());
    for (ri, r) in (1i64..).zip(rows) {
        let mut tcs = Vec::new();
        for c in r.elements_seq() {
            if is(c, DML, "extLst") {
                continue;
            }
            if !is(c, DML, "tc") {
                return Err(errorf!("row {ri} holds <{}>, not a cell", c.name()));
            }
            tcs.push(c);
        }
        if tcs.len() as i64 != ncols {
            return Err(errorf!(
                "row {ri} has {} cells for {ncols} grid columns",
                tcs.len()
            ));
        }
        let mut row = Vec::with_capacity(tcs.len());
        for (ci, c) in (1i64..).zip(tcs) {
            let cell =
                read_cell(c).map_err(|err| errorf!(wrap err; "row {ri} cell {ci}: {err}"))?;
            if ci - 1 + cell.grid_span > ncols {
                return Err(errorf!(
                    "row {ri} cell {ci}: gridSpan {} reaches past the {ncols} grid columns",
                    cell.grid_span
                ));
            }
            if ri - 1 + cell.row_span > rows.len() as i64 {
                return Err(errorf!(
                    "row {ri} cell {ci}: rowSpan {} reaches past the {} rows",
                    cell.row_span,
                    rows.len()
                ));
            }
            row.push(cell);
        }
        out.push(row);
    }
    Ok(out)
}

/// readCell reads one a:tc's spans and merge flags.
pub(crate) fn read_cell(tc: Node) -> std::result::Result<TableCell, gostd::Error> {
    let span = |name: &str| -> gostd::Result<i64> {
        let n = defaulted(attr_int(tc, name), 1)?;
        if n < 1 {
            return Err(errorf!("{name} {n} is not positive"));
        }
        Ok(n.min(1 << 30))
    };
    let flag = |name: &str| defaulted(attr_bool(tc, name), false);
    Ok(TableCell {
        elem: tc,
        body: child(tc, DML, "txBody"),
        grid_span: span("gridSpan")?,
        row_span: span("rowSpan")?,
        h_merge: flag("hMerge")?,
        v_merge: flag("vMerge")?,
    })
}
