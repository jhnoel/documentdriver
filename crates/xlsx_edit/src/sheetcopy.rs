use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CopyableRel reports whether CopySheet copies relationship r of a
/// worksheet: an external hyperlink (kept as it is) or an internal
/// printer settings part (the part is copied). Every other relationship
/// (tables, drawings, comments, VML, pivot tables, controls, anything
/// unknown) is not copied, and the caller refuses the copy.
pub fn copyable_rel(r: &opc::Relationship) -> bool {
    todo!()
}

impl Workspace {
    /// SheetRels returns the relationships of the worksheet from (its
    /// relationships part as the plan leaves it), nil for none; an error
    /// when the part does not parse.
    pub fn sheet_rels(&self, from: &SheetRef) -> std::result::Result<Vec<opc::Relationship>, gostd::Error> {
        todo!()
    }

    /// CopySheet adds a worksheet named name after the last sheet (as
    /// AddSheet does) holding text, the caller's copy of the worksheet
    /// from, and gives it a copy of from's relationships part with the same
    /// ids: an external hyperlink is kept as it is, and a printer settings
    /// part is copied to a new part beside it (printerSettingsN with the
    /// first free N and its extension) that the copied relationship targets;
    /// a printer settings relationship whose part is missing is kept as it
    /// is. A relationship CopyableRel refuses is an error, before anything
    /// is written. Then ReloadBook; it returns the new entry.
    pub fn copy_sheet(&self, from: &SheetRef, name: &str, text: &str) -> std::result::Result<SheetRef, gostd::Error> {
        todo!()
    }

    /// copyPrinterSettings copies the printer settings part relationship r
    /// of the sheet part from targets to a new part beside it, and returns
    /// the target the copy's relationship takes from sheet part to: relative
    /// as r's when both sheets share a folder, else absolute. It returns ""
    /// when r's part is missing (the relationship is kept as it is).
    pub(crate) fn copy_printer_settings(&self, rels: &opc::Rels, r: &opc::Relationship, from: &str, to: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}

/// NameCopy is one definedName CopyDefinedNames copies: the Index-th
/// definedName in document order (DefinedNames' order), given Text as
/// its formula.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NameCopy {
    pub index: i64,
    pub text: String,
}

impl Workspace {
    /// CopyDefinedNames appends, in the order of copies, a copy of each
    /// named definedName scoped to sheet, with its Text as the formula:
    /// every attribute but localSheetId is kept as stored, in its order. A
    /// name already in that scope (ignoring case, as strings.EqualFold, so
    /// one copied earlier counts) is an error; so is an index past the last
    /// definedName; a scope sheet the workbook does not have is
    /// ErrNotFound. It reads the names once, so its cost is linear in the
    /// names, not in the names times the copies.
    pub fn copy_defined_names(&self, sheet: &str, copies: &[NameCopy]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
