use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetEntry is one <sheet> of a workbook's <sheets>, in tab order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetEntry {
    /// Pos is the 0-based position in <sheets>, which a defined name's
    /// localSheetId refers to.
    pub pos: i64,
    /// Name is sheet@name as stored; State is sheet@state ("visible" when
    /// absent).
    pub name: String,
    pub state: String,
    /// SheetID is sheet@sheetId (ParseIndex), 0 when absent or malformed.
    pub sheet_id: i64,
    /// RID is the r:id, found by namespace (Transitional or Strict), not
    /// by prefix; "" when absent.
    pub rid: String,
}

/// SheetEntries returns the <sheet> children of sheets (which may be nil)
/// in the namespace of sheets itself, in order.
pub fn sheet_entries(sheets: impl Into<Option<Node>>) -> Vec<SheetEntry> {
    todo!()
}

/// RelsByID maps rels' relationships by id, the first of a repeated id
/// winning (as opc.Rels.Get answers). Build it once per source part: a
/// Get per entry would walk every relationship each time. A nil rels gives
/// an empty map.
pub fn rels_by_id(rels: Option<&opc::Rels>) -> std::collections::BTreeMap<String, opc::Relationship> {
    todo!()
}

/// SheetKind is what a <sheet> entry's relationship points at.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum SheetKind {
    #[default]
    KindMissing = 0,
    KindWorksheet = 1,
    KindChartsheet = 2,
    KindDialogsheet = 3,
    KindMacrosheet = 4,
    KindOther = 5,
}

/// ResolveSheet resolves entry e of the workbook whose relationships are
/// rels (the workbook part's) to its part and kind. byID, from RelsByID
/// over the same rels and built once, finds the relationship; rels only
/// resolves its target against the workbook part (TargetPart), never
/// looks one up. part is "" for KindMissing. problem says, in the read
/// notes' words, why the entry is KindMissing or KindOther ("" for the
/// four sheet kinds).
pub fn resolve_sheet(e: &SheetEntry, rels: Option<&opc::Rels>, by_id: &std::collections::BTreeMap<String, opc::Relationship>, pkg: &opc::Package) -> (String, SheetKind, String) {
    todo!()
}

/// DefinedName is one <definedName> of a workbook.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DefinedName {
    /// Name is definedName@name; Text the element's text (the formula).
    pub name: String,
    pub text: String,
    /// Local is localSheetId: -1 when absent (workbook scope), -2 when it
    /// is not the position of a sheet (not ParseIndex, or not below the
    /// sheet count): a scope that matches no sheet and not the workbook.
    pub local: i64,
    /// Hidden is definedName@hidden (IsTrue).
    pub hidden: bool,
}

/// DefinedNames returns the <definedName> children of el (which may be
/// nil) in the namespace of el itself, in order; nsheets is the number of
/// sheets, which bounds a valid localSheetId.
pub fn defined_names(el: impl Into<Option<Node>>, nsheets: i64) -> Vec<DefinedName> {
    todo!()
}
