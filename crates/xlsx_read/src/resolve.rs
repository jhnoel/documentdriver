use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// target is what a cell read reads: a worksheet and a rectangle.
#[derive(Clone, Default)]
pub(crate) struct Target {
    pub(crate) sheet: Option<Rc<SheetInfo>>,
    /// path is the flag the target came from ("--range" or "--sheet"),
    /// for unreadable_target.
    pub(crate) path: String,
    /// whole says the rectangle is the sheet's used range, known only
    /// after the scan (--sheet alone, or --range sheet:S).
    pub(crate) whole: bool,
    /// kind is the requested range's kind: formula.Cells, Rows or Cols;
    /// it decides how Range and Truncated.Next are written.
    pub(crate) kind: xlsx_formula::RangeKind,
    /// r1, c1, r2, c2 is the rectangle, inside the grid (a Rows range has
    /// c1 = 1, c2 = MaxCols; a Cols range r1 = 1, r2 = MaxRows). Unset
    /// when whole.
    pub(crate) r1: i64,
    pub(crate) c1: i64,
    pub(crate) r2: i64,
    pub(crate) c2: i64,
}

impl Book {
    /// resolve maps a cell read's --range and --sheet to a target.
    ///
    ///   - --sheet S alone, or --range sheet:S: the worksheet named S
    ///     (Book.Sheet), whole.
    ///   - --range R (model.ParseRef):
    ///   - RefRange: its sheet and range.
    ///   - RefName: the defined name (matched ignoring case; a sheet-scoped
    ///     name with that scope, else none: name:Local does not find a
    ///     sheet-scoped name). Its stored text must be exactly one Ref token
    ///     of formula.Lex, possibly padded with Space tokens, with a one-sheet
    ///     prefix (no workbook, no 3-D span) and a cell, area, rows or cols
    ///     body ("$" flags dropped); anything else (a constant, a formula, a
    ///     union, #REF!) is invalid_operation "name X does not refer to one
    ///     plain range". The sheet must exist (else not_found for the sheet).
    ///   - RefTable: the table's Ref (Book.Table).
    ///   - RefTableColumn: Table.ColumnRange.
    ///   - Both flags: the range's sheet must be the --sheet sheet (ignoring
    ///     case), else invalid_operation at --range ("the range is on
    ///     sheet X, not Y").
    ///   - Neither: not called (the summary runs instead).
    ///
    /// The target sheet must be a Worksheet: a chartsheet, dialogsheet or
    /// macrosheet is not an error but an empty read with a NoteSheetKind note
    /// (brief: "reading their cells is a note"); resolve returns it with
    /// whole set and the caller skips the scan. A MissingSheet is
    /// unreadable_target.
    ///
    /// Errors: invalid_operation for a malformed address (badAddress) or an
    /// unresolvable name; not_found for an unknown sheet, name, table or
    /// column; as listed in doc.go.
    pub(crate) fn resolve(&self, range_flag: &str, sheet_flag: &str) -> std::result::Result<Target, gostd::Error> {
        todo!()
    }
}

/// nameRange is the plain range a defined name's stored text refers to,
/// or ok false (the resolve rules for RefName).
pub(crate) fn name_range(text: &str) -> Option<(String, xlsx_formula::Range)> {
    todo!()
}
