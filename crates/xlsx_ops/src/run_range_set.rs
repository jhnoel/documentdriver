use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeSet is range.set.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct RangeSet {
    #[tag(json = "at", doc = "The range (Budget!A1:C3) or its top-left cell (Budget!A1).")]
    pub at: RangeAddress,
    #[tag(json = "values", doc = "Rows of values, top row first, all the same length; null leaves a cell empty, \"\" writes an empty string.")]
    pub values: Grid,
}

impl Spec for RangeSet {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeSet is range.set's entry in the operation table.
// PORT: the Go variable opRangeSet (run_range_set.go:16); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_set() -> OpDef {
    todo!()
}

impl RangeSet {
    /// Run writes every value as cell.set does (chunk G2), cell by cell in
    /// row-major order through one overlay; a null value empties the cell's
    /// content as range.clear does. Refusals are cell.set's, for the first
    /// cell that has one (path at). A cell whose value is what read shows
    /// is left alone (Env.unchanged), and values that are all what read
    /// shows are a no-op before any refusal (an array formula's anchor sent
    /// back as itself does not cut it). Changed: the range, when a cell was
    /// written.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Env {
    /// allUnchanged reports whether every value of grid, placed from (r1, c1)
    /// of s, is what read shows for its cell (Env.unchanged). It stops at the
    /// first cell that differs, so a write that changes its first cell pays
    /// for one check.
    pub(crate) fn all_unchanged(&self, s: &xlsx_edit::Sheet, r1: i64, c1: i64, grid: &Grid) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}
