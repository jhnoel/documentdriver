use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// sheet.add's and sheet.rename's rules and help lists (designer-owned).
// PORT: the Go variable sheetAddRules (rules_sheets.go:13); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn sheet_add_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable sheetRenameRules (rules_sheets.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn sheet_rename_rules() -> Vec<Rule> {
    todo!()
}

/// renameAdjusts is what sheet.rename rewrites; renameRefuses what it
/// refuses (operation_failed, detail the construct).
pub(crate) static RENAME_ADJUSTS: &'static [&'static str] = &[
    "cell formulas on every sheet",
    "defined names",
    "conditional formatting and data validation formulas",
    "hyperlink locations, a drawing hyperlink's included",
    "table calculated-column and totals-row formulas",
    "extension-list formulas (x14 conditional formatting, data validation, sparklines)",
];

pub(crate) static RENAME_REFUSES: &'static [&'static str] = &[
    "a chart or chartEx whose series reference the sheet (c:f, cx:f)",
    "a pivot cache whose worksheet source names the sheet",
    "a reference to the sheet from another workbook (external link)",
    "a formula naming the sheet that does not lex cleanly",
    "a drawing shape whose text link names the sheet",
    "a form control (ctrlProp or legacy VML) whose formulas name the sheet",
    "a relationships part that cannot be read (what names the sheet could go unseen)",
    "a table that cannot be read (unreadable_target)",
];

/// sheet.duplicate's rules and refusal list.
// PORT: the Go variable sheetDuplicateRules (rules_sheets.go:48); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn sheet_duplicate_rules() -> Vec<Rule> {
    todo!()
}

/// duplicateRefuses is what sheet.duplicate refuses (operation_failed
/// at at, detail the construct, unless said).
pub(crate) static DUPLICATE_REFUSES: &'static [&'static str] = &[
    "a sheet that is not a worksheet (chartsheet, dialog or macro sheet)",
    "a workbook with a VBA project",
    "a sheet holding any part but printer settings (a table, drawing or chart, comments or VML drawing, pivot table or control)",
    "a hyperlink stored as a relationship to a part of the package",
    "a sheet-scoped name whose formula names the sheet but does not lex cleanly",
    "a relationships part that cannot be read (unreadable_target)",
];

/// sheetNameProblem says what is wrong with a sheet name, "" when nothing
/// (Excel's rules; the integrity check's sheet.name-* kinds).
pub(crate) fn sheet_name_problem(name: &str) -> String {
    todo!()
}

/// sheet.set's rules (designer-owned).
// PORT: the Go variable sheetSetRules (rules_sheets.go:98); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn sheet_set_rules() -> Vec<Rule> {
    todo!()
}

/// deref is *p, or "" for nil.
pub(crate) fn deref(p: Option<&String>) -> String {
    todo!()
}

/// sheet.reorder's rules (designer-owned): the decoder checks the
/// addresses and position; the rest needs the workbook.
// PORT: the Go variable sheetReorderRules (rules_sheets.go:126); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn sheet_reorder_rules() -> Vec<Rule> {
    todo!()
}

/// sheet.delete's rules and help lists: at is the only field, so there
/// are no document-independent rules.
// PORT: the Go variable sheetDeleteRules (rules_sheets.go:131); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn sheet_delete_rules() -> Vec<Rule> {
    todo!()
}

/// deleteAdjusts is what sheet.delete rewrites or removes;
/// deleteRefuses what it refuses (operation_failed, detail the
/// construct).
pub(crate) static DELETE_ADJUSTS: &'static [&'static str] = &[
    "references to the sheet in cell formulas on other sheets (#REF!)",
    "references to its tables (#REF!)",
    "3-D spans with the sheet at an end (narrowed)",
    "defined names (#REF!; the sheet's own names are deleted)",
    "conditional formatting and data validation formulas",
    "the active tab",
    "the sheet's drawings, charts, images, comments and tables",
];

pub(crate) static DELETE_REFUSES: &'static [&'static str] = &[
    "the only sheet, or the last visible sheet",
    "a workbook with a VBA project",
    "a sheet holding a pivot table, slicer, timeline or other unmodelled part",
    "a chart or chartEx on another sheet whose series reference the sheet (c:f, cx:f)",
    "another table's calculated-column or totals-row formula that reads the sheet or its tables",
    "a relationships part that cannot be read (what reads the sheet could go unseen)",
    "a table of the sheet that cannot be read (unreadable_target)",
    "a pivot cache whose source is the sheet or one of its tables",
    "slicer or timeline caches, when the sheet has tables",
    "an extension list on another sheet that names the sheet (x14 formats, sparklines)",
    "a function qualified by the sheet's name",
    "a reference whose rewrite would not be a valid formula (an intersection with the sheet's range)",
];
