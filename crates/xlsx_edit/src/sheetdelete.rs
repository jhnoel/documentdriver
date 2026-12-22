use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetDeletion is what DeleteSheet removed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SheetDeletion {
    /// Names are the sheet-scoped defined names (definedName@name as
    /// stored) removed with the sheet, in document order.
    pub names: Vec<String>,
    /// Parts are the deleted parts: the sheet's part and the parts only it
    /// reached (OwnedParts).
    pub parts: Vec<String>,
}

impl Workspace {
    /// OwnedParts returns the index-th sheet's part and every part reachable
    /// from it through internal relationships that no other part reaches
    /// from the package's relationships, sorted by part key: its drawings and
    /// their charts and images, comments, VML, tables, pivot tables, printer
    /// settings. A part the rest of the package also reaches (a pivot cache,
    /// an image shared with another sheet) is not owned. When the walk cannot
    /// read some relationships part, or another sheet entry shares the
    /// sheet's part, it returns only what it can prove: the sheet's part
    /// alone, or nothing. A sheet whose part is missing owns nothing.
    pub fn owned_parts(&self, index: i64) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }

    /// RelTargets returns the parts the package reaches through a
    /// relationship of one of types (ctypes.Is, so Strict types match), by
    /// key, from one walk of every relationships part reachable from the
    /// package's: charts by RelChart, pivot caches by
    /// RelPivotCacheDefinition. It is linear in the relationships, where a
    /// content-type lookup per part is not. ok is false when some
    /// relationships part did not parse.
    pub fn rel_targets(&self, types: &[&str]) -> Option<std::collections::BTreeMap<String, String>> {
        todo!()
    }

    /// reach walks internal relationships from source (a part, or "/" for
    /// the package) and returns the parts it reaches, by key: source itself
    /// when it is a part, never the part keyed skip, and only parts the
    /// package has. visit, when set, sees every internal relationship to a
    /// part the package has, once per relationship. ok is false when some
    /// relationships part did not parse (what it names is unknown).
    pub(crate) fn reach(&self, source: &str, skip: &str, visit: Option<&mut dyn FnMut(&opc::Relationship, &str)>) -> Option<std::collections::BTreeMap<String, String>> {
        todo!()
    }

    /// DeleteSheet deletes the index-th sheet (tab order): its <sheet> entry,
    /// its workbook relationship, its part and the parts it owns
    /// (OwnedParts, each with its relationships part), then ReloadBook. What
    /// names a sheet by tab index follows: the sheet's own defined names
    /// (definedName@localSheetId equal to index) go, with definedNames when
    /// none is left, and a higher localSheetId drops by one; each
    /// workbookView's activeTab after the sheet drops by one, and one on the
    /// sheet moves to the sheet that takes its place (the one before when it
    /// was last), and firstSheet stays on a sheet. 0 is written by removing
    /// the attribute, as Excel writes it. The caller keeps a sheet visible,
    /// fixes the active tab's visibility and rewrites the references.
    pub fn delete_sheet(&self, index: i64) -> std::result::Result<SheetDeletion, gostd::Error> {
        todo!()
    }
}

/// shiftTab moves a workbookView tab index attribute (activeTab,
/// firstSheet; absent is 0) for deleting sheet index of n: an index after
/// it drops by one, and any index stays below n-1. 0 removes the
/// attribute. A value that is not an index is left as it is.
pub(crate) fn shift_tab(h: &ooxml_edit::Handle, e: impl Into<Option<Node>>, attr: &str, index: i64, n: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}
