use crate::*;
use std::cell::RefCell;
use std::rc::Rc;

/// Held is the formatting a plan's inserts pushed past the sheet's last
/// row or column (ruling B52): a plan's intermediate states are not
/// files, so what an insert pushes past the grid is cut only when the
/// plan ends, and a later delete of the same plan that pulls the edge
/// back brings it back. It is not in the sheet's text: internal/xlsx/shift
/// moves it with every structural edit of the sheet and puts back what
/// returns inside the grid; whatever is still held when the plan ends is
/// simply not written. Positions are in the sheet's current frame and lie
/// past the grid (a row past 1,048,576, a column past XFD). It is at most
/// the elements the inserts cut.
#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub struct Held {
    /// Rows are whole rows past the last row (formatting only: their
    /// attributes and cells with only a style), ascending by Num.
    pub rows: RefCell<Vec<HeldRow>>,
    /// Cells are cells with only a style past the last column, in rows
    /// inside the grid, ascending by row then column.
    pub cells: RefCell<Vec<HeldCell>>,
    /// Cols are the parts of cols runs past the last column, ascending.
    pub cols: RefCell<Vec<HeldCol>>,
    /// ColsTags are the start and end tags of the cols element when the
    /// inserts left it with no run (so it was removed), for putting it
    /// back.
    pub cols_tags: RefCell<[String; 2]>,
}

/// HeldRow is one row past the last row: Num is its row number now, XML
/// the text before it (whitespace since the previous row) and the row
/// element as it was when it was pushed off (its r and its cells' r name
/// the row it had then).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeldRow {
    pub num: i64,
    pub xml: String,
}

/// HeldCell is one cell past the last column: Row and Col its position
/// now, XML the text before it in its row and the cell element as it was
/// when it was pushed off.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeldCell {
    pub row: i64,
    pub col: i64,
    pub xml: String,
}

/// HeldCol is columns Min..Max (now) of a cols run past the last column.
/// XML is the col element as it was when the columns were pushed off
/// (its attributes other than min and max are the columns' format), with
/// the text before it for a run pushed off whole. Tail is set for the
/// columns of a run an insert clipped at the last column (the rest of
/// the run stayed in the grid).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeldCol {
    pub min: i64,
    pub max: i64,
    pub xml: String,
    pub tail: bool,
}

impl Held {
    /// Empty reports whether h holds nothing.
    pub fn empty(&self) -> bool {
        self.rows.borrow().is_empty()
            && self.cells.borrow().is_empty()
            && self.cols.borrow().is_empty()
    }
}

impl Sheet {
    /// Held returns what the plan's inserts pushed past the sheet's grid
    /// and still hold (nil when nothing).
    pub fn held(&self) -> Option<Rc<Held>> {
        self.held.borrow().clone()
    }

    /// SetHeld replaces what the sheet holds past its grid (nil or an empty
    /// Held: nothing).
    pub fn set_held(&self, h: impl Into<Option<Rc<Held>>>) {
        *self.held.borrow_mut() = h.into().filter(|h| !h.empty());
    }
}
