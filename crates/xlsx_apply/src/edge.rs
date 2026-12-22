use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// edgeBand is the lines one insert pushes past the grid, read before it
/// runs.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct EdgeBand {
    pub(crate) sheet: String,
    pub(crate) rows: bool,
    /// lo and hi are the lines pushed off, in the frame before the
    /// insert; before is what each of them that held formatting held
    /// (edgeLines).
    pub(crate) lo: i64,
    pub(crate) hi: i64,
    pub(crate) before: std::collections::BTreeMap<i64, String>,
}

/// edgeBefore returns the band op pushes past the grid and what its lines
/// hold, read before op runs; nil when op is not a row.insert or
/// column.insert, when no line of the band holds anything, or when the
/// sheet cannot be read (the op then refuses on its own).
///
/// Cost: for a row insert, the sheet's pending edits flushed (as the
/// insert does first anyway, Sheet.Pieces) and its index's last rows; a
/// scan of the band's rows only when one of them exists. For a column
/// insert, the cols element and one scan of the sheet for cells in the
/// band's columns.
pub(crate) fn edge_before(ws: &Rc<xlsx_edit::Workspace>, op: &dyn xlsx_ops::Spec) -> Option<EdgeBand> {
    todo!()
}

/// insertCount is an insert's count (default 1).
pub(crate) fn insert_count(c: Option<&i64>) -> i64 {
    todo!()
}

/// rowsInBand reports whether ix holds a row numbered lo or more.
pub(crate) fn rows_in_band(ix: &xlsx_sheet::Index, lo: i64) -> bool {
    todo!()
}

/// rowsIn returns the numbers of the rows ix holds from lo to hi,
/// ascending, walking its rows from the last (rows are in order).
pub(crate) fn rows_in(ix: &xlsx_sheet::Index, lo: i64, hi: i64) -> Vec<i64> {
    todo!()
}

/// edgeLines returns what each line lo..hi of s holds (rows: the row's
/// attributes but r and spans, and its cells; columns: the attributes of
/// the cols run covering it but min and max, and its cells), keyed by
/// line, for the lines that hold anything; with only set, for those
/// lines alone. A cell is its row or column, its style, and whether it
/// holds a value or formula.
pub(crate) fn edge_lines(s: &xlsx_edit::Sheet, rows: bool, lo: i64, hi: i64, only: &std::collections::BTreeMap<i64, String>) -> std::result::Result<std::collections::BTreeMap<i64, String>, gostd::Error> {
    todo!()
}

/// colRun is one col element of a sheet's cols: its span and its
/// attributes but min and max, as written (name="value" pairs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ColRun {
    pub(crate) min: i64,
    pub(crate) max: i64,
    pub(crate) attrs: String,
}

/// colRunAttrs returns the runs of every cols element of s, in order;
/// none when it has no cols.
pub(crate) fn col_run_attrs(s: &xlsx_edit::Sheet) -> std::result::Result<Vec<ColRun>, gostd::Error> {
    todo!()
}

/// edgeRecord is what one insert pushed past the grid that held
/// formatting: the lines, by input number, with what each held then.
#[derive(Clone)]
pub(crate) struct EdgeRecord {
    /// in is the sheet's input name; s the sheet (the output is read
    /// from it when the plan ends).
    pub(crate) in_: String,
    pub(crate) s: Rc<xlsx_edit::Sheet>,
    pub(crate) rows: bool,
    /// lines are the input numbers of the lines pushed off, ascending,
    /// and before what each held (edgeLines).
    pub(crate) lines: Vec<i64>,
    pub(crate) before: Vec<String>,
}

impl Origins {
    /// edgeHeld records what insert b pushed past the grid, by input line
    /// number (lines an earlier op of the plan made are left out). It is
    /// called after the insert ran and before step records its edit, so
    /// b's lines are in the frame of the plan's earlier edits.
    pub(crate) fn edge_held(&self, b: &EdgeBand, ws: &Rc<xlsx_edit::Workspace>) -> Option<Rc<EdgeRecord>> {
        todo!()
    }
}

/// isRowEdit reports whether e inserts or deletes rows.
pub(crate) fn is_row_edit(e: &xlsx_formula::Edit) -> bool {
    todo!()
}

impl Origins {
    /// edgeCut returns, when the plan has ended, the deleted addresses of
    /// the lines recs held that are still past the grid (their input number
    /// carried through every edit of the plan on the sheet lands past the
    /// last row or column) and whose number reads differently in the output
    /// than it read when pushed off: each run of consecutive lines of one
    /// record as one address, in the input's numbering, records in plan
    /// order. A line a later delete brought back is not listed; nor is one
    /// on a sheet the plan deleted.
    pub(crate) fn edge_cut(&self, ws: &Rc<xlsx_edit::Workspace>, recs: &[Rc<EdgeRecord>]) -> Vec<String> {
        todo!()
    }

    /// forward returns where input line l of the sheet whose input name is
    /// in lies after every edit of the plan on it along the axis (rows or
    /// columns), on a grid with no last line: what an insert pushed past the
    /// edge is past it by that much, and a delete brings it back.
    pub(crate) fn forward(&self, in_: &str, rows: bool, l: i64) -> i64 {
        todo!()
    }
}
