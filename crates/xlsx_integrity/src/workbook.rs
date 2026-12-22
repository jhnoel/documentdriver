use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Checker {
    /// checkWorkbook checks workbook.xml and returns its sheets with the parts
    /// they name.
    pub(crate) fn check_workbook(&self, wb: &str, rels: Option<&opc::Rels>) -> Vec<SheetInfo> {
        todo!()
    }
}

/// relOf returns the relationship named id and whether it exists.
pub(crate) fn rel_of(by_id: &std::collections::BTreeMap<String, opc::Relationship>, id: &str) -> Option<opc::Relationship> {
    todo!()
}

impl Checker {
    /// checkSheetName applies Excel's rules to a sheet name: not empty, at
    /// most 31 characters, none of : \ / ? * [ ], no apostrophe at either end
    /// and not "History" (reserved), unique ignoring case.
    pub(crate) fn check_sheet_name(&self, wb: &str, name: &str, seen: &mut std::collections::BTreeMap<String, bool>) {
        todo!()
    }

    /// checkDefinedNames checks the names of the workbook: unique per scope
    /// ignoring case, valid, not shaped like a cell reference, with a sheet
    /// scope that exists. What a name refers to is not lexed (pending).
    pub(crate) fn check_defined_names(&self, wb: &str, root: Node, nsheets: i64) {
        todo!()
    }
}

/// validName reports whether s can be a defined name: a letter, _ or \
/// first, then letters, digits, _ . \ and ?, no spaces.
pub(crate) fn valid_name(s: &str) -> bool {
    todo!()
}
