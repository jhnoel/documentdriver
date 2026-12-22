use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetSet is sheet.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SheetSet {
    #[tag(json = "at", doc = "The sheet: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(json = "state", doc = "visible, hidden or very_hidden (hidden from Excel's Unhide list too), as read shows it.")]
    pub state: Option<String>,
    #[tag(json = "freeze", doc = "The first cell that scrolls, as read shows it: B2 keeps row 1 and column A in view, A2 the top row, B1 the first column; A1 unfreezes.")]
    pub freeze: Option<String>,
}

impl Spec for SheetSet {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSheetSet is sheet.set's entry in the operation table.
// PORT: the Go variable opSheetSet (run_sheet_set.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_sheet_set() -> OpDef {
    todo!()
}

/// storedState maps sheet.set's state values to sheet@state as stored.
pub(crate) static STORED_STATE: LazyLock<std::collections::BTreeMap<&'static str, &'static str>> = LazyLock::new(|| std::collections::BTreeMap::from([("hidden", "hidden"), ("very_hidden", "veryHidden"), ("visible", "visible")]));

impl SheetSet {
    /// Run applies sheet.set. not_found for the sheet. state: the same state is a no-op;
    /// hiding the last visible sheet is operation_failed (path state). A
    /// sheet hidden while a workbookView's activeTab names it moves that
    /// view to the nearest visible sheet to its right, else to its left
    /// (Excel's choice; no bookViews is one view on sheet 0) and selects the
    /// new active worksheet's tab; a hidden worksheet's tab is never left
    /// selected. freeze: a worksheet only
    /// (operation_failed on a chartsheet or other sheet); a freeze the
    /// first sheetView already has (sheet.Freeze, so a frozenSplit pane
    /// counts) in every view is a no-op (FrozenAt: A1 over a pane that does
    /// not parse is one too); otherwise FreezeViews over sheetViews.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// setState applies state to ref and reports whether anything changed.
    pub(crate) fn set_state(&self, env: &Env, ref_: &xlsx_edit::SheetRef) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}

/// nearestVisible is the index of the visible sheet nearest to index:
/// the first to its right, else the last to its left (the caller has
/// made sure there is one).
pub(crate) fn nearest_visible(sheets: &[xlsx_edit::SheetRef], index: i64) -> i64 {
    todo!()
}

/// selectTab sets (on) or clears tabSelected on a worksheet's
/// sheetViews; another kind of sheet is left alone.
pub(crate) fn select_tab(env: &Env, ref_: &xlsx_edit::SheetRef, on: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl SheetSet {
    /// setFreeze applies freeze to ref and reports whether anything changed.
    pub(crate) fn set_freeze(&self, env: &Env, ref_: &xlsx_edit::SheetRef) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}
