use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Grid limits of a worksheet (ECMA-376 Part 1 §18.3.1.73 and the
/// ST_CellRef range: rows 1 to 1,048,576, columns A to XFD).
pub const MAX_ROWS: i64 = 1048576;

pub const MAX_COLS: i64 = 16384;

/// Cell is one A1 cell reference. Row and Col are 1-based; RowAbs and
/// ColAbs are the "$" flags.
///
/// (Go: `Cell`)
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaCell {
    pub row: i64,
    pub col: i64,
    pub row_abs: bool,
    pub col_abs: bool,
}

impl FormulaCell {
    /// String writes the cell in A1 form with its "$" flags.
    pub fn string(self) -> String {
        todo!()
    }

    /// write appends the cell in A1 form with its "$" flags to b.
    pub(crate) fn write(self, b: &mut String) {
        todo!()
    }
}

/// RangeKind says which coordinates a Range carries.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum RangeKind {
    #[default]
    Cells = 0,
    Rows = 1,
    Cols = 2,
}

/// Range is an A1 range: a cell, an area, whole rows or whole columns.
/// From and To are as written (a reversed area such as B2:A1 is kept
/// reversed); Single marks a lone cell written without ":".
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Range {
    pub kind: RangeKind,
    pub from: FormulaCell,
    pub to: FormulaCell,
    pub single: bool,
}

impl Range {
    /// String writes the range in A1 form, a lone cell without ":".
    pub fn string(self) -> String {
        todo!()
    }

    /// write appends the range in A1 form to b, a lone cell without ":".
    pub(crate) fn write(self, b: &mut String) {
        todo!()
    }
}

/// writeRow appends the row number in A1 form to b, with "$" when absolute.
pub(crate) fn write_row(b: &mut String, c: FormulaCell) {
    todo!()
}

/// writeCol appends the column name in A1 form to b, with "$" when absolute.
pub(crate) fn write_col(b: &mut String, c: FormulaCell) {
    todo!()
}

impl Range {
    /// Bounds returns the rows and columns the range covers, smallest first;
    /// a Rows range covers every column and a Cols range every row.
    pub fn bounds(self) -> (i64, i64, i64, i64) {
        todo!()
    }

    /// Contains reports whether the cell at row, col is inside the range.
    pub fn contains(self, row: i64, col: i64) -> bool {
        todo!()
    }
}

/// order returns a and b smallest first.
pub(crate) fn order(a: i64, b: i64) -> (i64, i64) {
    todo!()
}

/// ColumnName is the letters of 1-based column n (1 is A, 16384 is XFD).
/// It returns "" for n below 1.
pub fn column_name(n: i64) -> String {
    todo!()
}

/// ColumnIndex is the 1-based column of letters such as "A" or "xfd"; ok is
/// false when s is not one to three letters or is past XFD.
pub fn column_index(s: &str) -> Option<i64> {
    todo!()
}

/// scanCol reads "$"? letters{1,3} at s[i:], returning the column, its flag
/// and the end. It does not check bounds beyond three letters.
pub(crate) fn scan_col(s: &str, i: i64) -> Option<(i64, bool, i64)> {
    todo!()
}

/// scanRow reads "$"? digits at s[i:], returning the row, its flag and the
/// end; ok is false for no digits or a row outside 1 to MaxRows.
pub(crate) fn scan_row(s: &str, i: i64) -> Option<(i64, bool, i64)> {
    todo!()
}

/// scanCell reads one A1 cell at s[i:] and returns its end.
pub(crate) fn scan_cell(s: &str, i: i64) -> Option<(FormulaCell, i64)> {
    todo!()
}

/// scanRange reads the longest range at s[i:]: an area, a cell, whole
/// columns or whole rows. It does not look at what follows.
pub(crate) fn scan_range(s: &str, i: i64) -> Option<(Range, i64)> {
    todo!()
}

/// ParseCell parses one A1 cell such as "B2" or "$B$2" (letters in either
/// case).
pub fn parse_cell(s: &str) -> Option<FormulaCell> {
    todo!()
}

/// ParseRange parses an A1 range: "A1", "A1:B2", "A:C", "1:3", each part
/// with optional "$" flags.
pub fn parse_range(s: &str) -> Option<Range> {
    todo!()
}

/// ParseSqref parses a space-separated list of ranges (ST_Sqref), as in a
/// mergeCell, conditional formatting or data validation sqref. Runs of
/// spaces between ranges are accepted; an empty list is not.
pub fn parse_sqref(s: &str) -> Option<Vec<Range>> {
    todo!()
}

/// LooksLikeCellRef reports whether s, ignoring case, reads as a cell
/// reference in A1 form ("A1", "xfd1048576", with or without "$") or R1C1
/// form ("R", "C", "RC", "R1", "C2", "R1C1", "R[-1]C[2]"). A sheet or
/// defined name that looks like one cannot be written bare.
pub fn looks_like_cell_ref(s: &str) -> bool {
    todo!()
}

/// looksLikeR1C1 matches R<part>?C<part>? with at least one of R and C,
/// where a part is digits or a bracketed signed offset, ignoring case.
pub(crate) fn looks_like_r1_c1(s: &str) -> bool {
    todo!()
}

/// r1c1Part skips digits or "[" signed digits "]" at s[i:]; -1 means a
/// malformed bracket.
pub(crate) fn r1c1_part(s: &str, i: i64) -> i64 {
    todo!()
}

/// isASCIILetter reports whether c is an ASCII letter.
pub(crate) fn is_ascii_letter(c: u8) -> bool {
    todo!()
}

/// isDigit reports whether c is an ASCII digit.
pub(crate) fn is_digit(c: u8) -> bool {
    todo!()
}
