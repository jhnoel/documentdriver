use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DefinedName is one <definedName> as stored.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefinedName {
    /// Name is @name; Sheet the scope sheet's name ("" for workbook scope,
    /// and for a localSheetId that names no sheet: LocalID then says
    /// which); Text the stored formula; Hidden @hidden.
    pub name: String,
    pub sheet: String,
    pub text: String,
    /// -1 when absent
    pub local_id: i64,
    pub hidden: bool,
}

impl Workspace {
    /// namesRoot returns the workbook tree's root, or its load error.
    pub(crate) fn names_root(&self) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }

    /// DefinedNames returns the workbook's defined names in document order.
    pub fn defined_names(&self) -> std::result::Result<Vec<DefinedName>, gostd::Error> {
        todo!()
    }

    /// findName returns the definedName element named name in scope sheet
    /// ("" for workbook scope), ignoring case. A name whose localSheetId is
    /// invalid (LocalID -2) is in no scope: it matches neither a sheet nor
    /// the workbook.
    pub(crate) fn find_name(&self, name: &str, sheet: &str) -> std::result::Result<Option<Node>, gostd::Error> {
        todo!()
    }

    /// AddDefinedName appends <definedName name localSheetId?>text</definedName>
    /// to definedNames (made in x:CT_Workbook order when missing). A name
    /// already in that scope (ignoring case) is an error (the op refuses
    /// first); a scope sheet the workbook does not have is ErrNotFound.
    pub fn add_defined_name(&self, name: &str, sheet: &str, text: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// addDefinedName is AddDefinedName, with hidden="1" written after the
    /// scope when hidden is set (the attribute order Excel writes).
    pub(crate) fn add_defined_name_(&self, name: &str, sheet: &str, text: &str, hidden: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SetDefinedName replaces the stored formula of the name (keeping its
    /// attributes); ErrNotFound when there is none.
    pub fn set_defined_name(&self, name: &str, sheet: &str, text: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// DeleteDefinedName removes the name, and definedNames when it empties
    /// (survey R7); ErrNotFound when there is none.
    pub fn delete_defined_name(&self, name: &str, sheet: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// NameText is a new stored formula for the Index-th definedName in
/// document order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NameText {
    pub index: i64,
    pub text: String,
}

impl Workspace {
    /// SetDefinedNameTexts rewrites the stored formula of each named
    /// definedName (the structural shift's write-back of shift.DefinedName,
    /// and sheet.rename's and sheet.delete's), in one walk of the names and with one workbook handle,
    /// so its cost is linear in the names, not in the names times the
    /// edits; edits are in ascending Index order. An edit whose text the
    /// name already has changes nothing; an index that is not ascending or
    /// past the last definedName is an error.
    pub fn set_defined_name_texts(&self, edits: &[NameText]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// AddSheet adds an empty worksheet named name after the last sheet: the
    /// part worksheets/sheetN.xml beside the workbook part
    /// (/xl/worksheets/sheetN.xml for /xl/workbook.xml; the first free N) holding
    /// BlankWorksheet in the workbook's namespace, its content-type override,
    /// a workbook relationship and a <sheet> entry (sheetId the largest plus
    /// one), then ReloadBook. The caller checks the name.
    pub fn add_sheet(&self, name: &str) -> std::result::Result<SheetRef, gostd::Error> {
        todo!()
    }

    /// addWorksheet adds the worksheet part /xl/worksheets/sheetN.xml (the
    /// first free N) holding data, its content-type override, a workbook
    /// relationship and a <sheet> entry named name after the last one
    /// (sheetId the largest plus one), then ReloadBook. It returns the new
    /// entry.
    pub(crate) fn add_worksheet(&self, name: &str, data: &[u8]) -> std::result::Result<SheetRef, gostd::Error> {
        todo!()
    }

    /// addSheetEntry adds a workbook relationship to the worksheet part
    /// and a <sheet> entry named name for it after the last one (sheetId the
    /// largest plus one), then ReloadBook. The relationship's target is
    /// relative to the workbook's folder when the part is under it (as
    /// Excel writes worksheets/sheetN.xml), else absolute.
    pub(crate) fn add_sheet_entry(&self, name: &str, part: &str) -> std::result::Result<SheetRef, gostd::Error> {
        todo!()
    }
}

/// relPrefix returns the prefix bound at n to a relationships namespace
/// (Transitional, then Strict) and that namespace; "" and the namespace
/// matching n's own (Strict's for a Strict workbook) when none is bound.
pub(crate) fn rel_prefix(n: Node) -> (String, String) {
    todo!()
}

/// BlankWorksheet is the worksheet sheet.add writes, in namespace ns.
pub fn blank_worksheet(ns: &str) -> String {
    todo!()
}

impl Workspace {
    /// RenameSheet sets the sheet entry's name (the caller checks it and
    /// rewrites the references), then ReloadBook.
    pub fn rename_sheet(&self, old: &str, name: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// PartText returns a small part's current bytes as text, for kernels
    /// that read it (drawings, comments, pivot caches, tables); "" and no
    /// error for a part the package does not have.
    pub fn part_text(&self, part: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// SetPartText replaces a small part that no tree edit of this plan has
    /// touched (a table part, rewritten by shift.Table) with text, declared
    /// as a whole. Text equal to the current bytes changes nothing.
    pub fn set_part_text(&self, part: &str, text: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
