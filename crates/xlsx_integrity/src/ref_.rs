use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Excel's limits, as findings (not opc.Limits).
pub(crate) const MAX_ROWS: i64 = 1048576;

pub(crate) const MAX_COLS: i64 = 16384;

pub(crate) const MAX_CELL_CHARS: i64 = 32767;

pub(crate) const MAX_FORMULA_LEN: i64 = 8192;

pub(crate) const MAX_SHEET_NAME: i64 = 31;

pub(crate) const MAX_DEFINED_NAME: i64 = 255;

/// parseCell reads an A1 cell reference (no sheet, no $) into its 1-based
/// column and row. The values may exceed Excel's limits; ok is false only
/// when s is not letters followed by digits, or is absurdly long.
///
/// It is not formula.ParseCell, which refuses a column past XFD or a row
/// past 1,048,576: a cell there must still be read, so an out-of-range
/// column is a LimitColumn finding and a mismatched row is
/// WorksheetCellRow, not a malformed reference.
pub(crate) fn parse_cell(s: &str) -> Option<(i64, i64)> {
    todo!()
}

/// rect is a range's corners, 1-based and inclusive.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Rect {
    pub(crate) c1: i64,
    pub(crate) r1: i64,
    pub(crate) c2: i64,
    pub(crate) r2: i64,
}

/// parseRange reads "A1" or "A1:B2" (corners in any order are normalised)
/// into a rect.
///
/// It is not formula.ParseRange: that parser refuses a column past XFD or
/// a row past 1,048,576. A range whose corners exceed the grid still has
/// to be read here — a merge, array or table ref then fails its own
/// inLimits check, and a dimension names it without a finding — so the
/// corners must come through beyond the limits.
pub(crate) fn parse_range(s: &str) -> Option<Rect> {
    todo!()
}

impl Rect {
    /// inLimits reports whether the rect's far corner is within Excel's grid limits.
    pub(crate) fn in_limits(self) -> bool {
        todo!()
    }

    /// overlaps reports whether the rect and o share at least one cell.
    pub(crate) fn overlaps(self, o: Rect) -> bool {
        todo!()
    }

    /// contains reports whether the cell at column col and row row is in the rect.
    pub(crate) fn contains(self, col: i64, row: i64) -> bool {
        todo!()
    }
}

/// cellName is the A1 name of a cell.
pub(crate) fn cell_name(col: i64, row: i64) -> String {
    todo!()
}
