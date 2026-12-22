use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// shownLines returns deleted with each row and column address (in the
/// input's numbering, as origins lists them) cut to the lines the input
/// held something in (R1: deleted lists only what read showed in the
/// input; an empty row is not a unit that went away). A line holds
/// something when the input stores in it a cell with a value, a formula
/// or a style other than the default, a row element with attributes
/// other than r and spans, or a cols run with attributes other than min
/// and max (what the edge rule C7 counts, edgeLines). An address whose
/// lines held nothing is left out; one whose held lines are not
/// consecutive is listed as their runs, in order. Other addresses are
/// kept as they are, and so is a line address on a sheet the input
/// cannot read (what it held cannot be derived).
///
/// Cost: nothing when deleted holds no row or column address; otherwise
/// the input opened once (its workbook) and, per address, its sheet's
/// index (rows) or cols and one scan of its band.
pub(crate) fn shown_lines(input: &[u8], deleted: &[String]) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}

/// heldLines reports, for each line lo..hi of s (rows when rows, else
/// columns), whether it holds something as shownLines counts it.
pub(crate) fn held_lines(s: &xlsx_edit::Sheet, rows: bool, lo: i64, hi: i64) -> std::result::Result<Vec<bool>, gostd::Error> {
    todo!()
}
