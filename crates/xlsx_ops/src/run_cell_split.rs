use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CellSplit is cell.split.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CellSplit {
    #[tag(json = "at", doc = "The merged range, exactly as read lists it in merges: Budget!A1:C1.")]
    pub at: RangeAddress,
}

impl Spec for CellSplit {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCellSplit is cell.split's entry in the operation table.
// PORT: the Go variable opCellSplit (run_cell_split.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_cell_split() -> OpDef {
    todo!()
}

impl CellSplit {
    /// Run (chunk G10) removes the mergeCell whose ref is the range; a range
    /// that is not a merge is not_found (path at). An emptied mergeCells is
    /// removed (R7). Changed: the range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
