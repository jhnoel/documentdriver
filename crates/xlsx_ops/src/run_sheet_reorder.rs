use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SheetReorder is sheet.reorder.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SheetReorder {
    #[tag(json = "at", doc = "The sheet to move: sheet:Budget, or $name.")]
    pub at: SheetAddress,
    #[tag(json = "to", doc = "The sheet it goes next to.")]
    pub to: SheetAddress,
    #[tag(json = "position", doc = "Before or after to.", enum_ = "before,after")]
    pub position: Position,
}

impl Spec for SheetReorder {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opSheetReorder is sheet.reorder's entry in the operation table.
// PORT: the Go variable opSheetReorder (run_sheet_reorder.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_sheet_reorder() -> OpDef {
    todo!()
}

impl SheetReorder {
    /// Run applies sheet.reorder: not_found for either sheet (path at or
    /// to); a sheet moved next to itself is operation_failed (path to); a
    /// move that leaves the order as it was is a no-op. edit.MoveSheet moves
    /// the entry and renumbers what names a sheet by index. If any cell
    /// formula on a worksheet or defined name has a 3-D span whose sheets
    /// change (SpanMoved), the save asks for recalculation (MarkValues: the
    /// stale-values hazard). Changed: the moved sheet.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// spansMoved reports whether a defined name or a worksheet's cell
/// formula has a 3-D span the move changed; a worksheet that cannot be
/// read counts as changed.
pub(crate) fn spans_moved(env: &Env, before: &[String], after: &[String]) -> std::result::Result<bool, gostd::Error> {
    todo!()
}
