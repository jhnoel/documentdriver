use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Workbook is `xlsx read <file>` with neither --range nor --sheet: the
/// workbook summary.
///
///   - sheets: every <sheet> in tab order (SheetEntry). For a Worksheet,
///     dimension comes from sheet.Head of its text (the cells are not
///     tokenized), and the part is forgotten after (Book.Forget), so the
///     summary holds one sheet's text at a time. A worksheet whose head
///     does not scan gets no dimension and a NoteSheet note; a stored
///     dimension that does not parse as a range likewise. A chartsheet,
///     dialogsheet or macrosheet is listed with a NoteSheetKind note ("a
///     chartsheet has no cells to read"); a MissingSheet with its
///     NoteSheet note from openBook. tables lists Book.Tables names.
///     freeze is sheet.Freeze of the first sheetView (a NoteSheet note
///     when a frozen pane does not parse).
///   - names: every defined name (NameEntry), hidden and _xlnm. ones
///     included, as stored (approved); hidden is definedName@hidden.
///   - tables: every table of every worksheet, in sheet order then
///     relationship order (TableEntry).
///   - values_stale: Book.FullCalcOnLoad.
///   - properties: the core properties (coreprops.Read); a part that
///     cannot be read is a NotePart note.
///   - notes: Book.Notes.List().
///
/// Errors: the invalid_document cases of openBook; nothing else fails.
pub fn workbook(input: &[u8], opt: &Options) -> std::result::Result<WorkbookResult, gostd::Error> {
    todo!()
}

/// sheetKindWord is the noun for a non-worksheet sheet kind's note.
pub(crate) fn sheet_kind_word(k: SheetKind) -> String {
    todo!()
}
