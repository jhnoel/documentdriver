use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CellFacts is what the writer knows of a target cell before a write.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CellFacts {
    pub row: i64,
    pub col: i64,
    /// Exists and Raw are the cell as it stands (edit.Cell).
    pub exists: bool,
    pub raw: xlsx_sheet::RawCell,
    /// Style is the s the write starts from: the cell's own, or
    /// Sheet.DefaultStyle for a new cell; NumFmt the kind of its number
    /// format (numfmt.Classify; General when the format is unknown);
    /// HasStyles whether a style can be added (false only for a Strict
    /// workbook with no styles part: edit.ErrNoStyles; a transitional one
    /// plans against edit.DefaultStyles).
    pub style: i64,
    pub num_fmt: xlsx_numfmt::Kind,
    pub has_styles: bool,
    /// Date1904 is the workbook's date system.
    pub date1904: bool,
    /// Anchors are the sheet's array and data-table anchors
    /// (sheet.Index.Anchors); Tables its tables.
    pub anchors: Vec<xlsx_sheet::Anchor>,
    pub tables: Vec<xlsx_edit::TableRef>,
}

/// CellWrite is what to do.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct CellWrite {
    /// Clear empties the cell's content (an Empty value): Sheet.ClearCell.
    pub clear: bool,
    /// Content is the new content, for edit.RenderCell with Style.
    pub content: xlsx_edit::Content,
    /// Style is the s to write; DateFormat, when not 0, is the built-in
    /// numFmt id (14, 22 or 21) Style must take first
    /// (Styles.WithNumFmt): a date or time into a cell whose format is not
    /// a date or time format (decision 9).
    pub style: i64,
    pub date_format: i64,
    /// Unshare says the cell is a shared formula's master (Raw.F shared
    /// with text): its group is unshared before the write.
    pub unshare: bool,
}

/// PlanCell plans writing v into the cell f describes. Refusals are
/// Rejections with Field "" (the glue sets the field):
///
///   - operation_failed: the cell is inside the ref of a multi-cell array
///     formula, dynamic-array spill or data table (anchor or member),
///     detail "an array formula at Budget!A1:A3"-style text without the
///     sheet (the glue qualifies it); the cell is in a table's header row
///     (rows Ref.From.Row .. +HeaderRows-1), detail "the header of table
///     T" (decision 13).
///   - unreadable_target: a date or time when !HasStyles.
///
/// Content: numbers, strings (including ""), booleans and errors as
/// they are; a date or time is its serial (numfmt.ToSerial with
/// Date1904) as a number; a formula is formula.Store of its text (the
/// decoder validated it). DateFormat: 14 for Date, 22 for DateTime, 21
/// for Time when NumFmt is not Date, DateTime or Time.
pub fn plan_cell(f: &CellFacts, v: &CellValue) -> std::result::Result<CellWrite, gostd::Error> {
    todo!()
}
