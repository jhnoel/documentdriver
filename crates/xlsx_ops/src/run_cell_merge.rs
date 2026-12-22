use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CellMerge is cell.merge.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CellMerge {
    #[tag(json = "at", doc = "The range to merge: Budget!A1:C1.")]
    pub at: RangeAddress,
}

impl Spec for CellMerge {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCellMerge is cell.merge's entry in the operation table.
// PORT: the Go variable opCellMerge (run_cell_merge.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_cell_merge() -> OpDef {
    todo!()
}

impl CellMerge {
    /// Run (chunk G9) adds a mergeCell to mergeCells (created where the
    /// schema puts it; count updated). A range the sheet already merges is a
    /// no-op (read's own value). A range that overlaps an existing
    /// merge, or crosses a table, an array formula or a spill, is
    /// operation_failed (path at). Changed: the range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// hasMerge reports whether mergeCells (the sheet's element) holds a
/// merge of exactly r1:c1..r2:c2. A mergeCells that cannot be read holds
/// none here; AddMerge reports it.
pub(crate) fn has_merge(merge_cells: &str, r1: i64, c1: i64, r2: i64, c2: i64) -> bool {
    todo!()
}
