use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MergeCells is cell.merge (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct MergeCells {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "row_span")]
    pub row_span: Whole,
    #[tag(json = "column_span")]
    pub column_span: Whole,
}

impl Spec for MergeCells {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCellMerge is cell.merge's entry in the operation table.
// PORT: the Go variable opCellMerge (run_cell_merge.go:16); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_cell_merge() -> OpDef {
    todo!()
}

impl MergeCells {
    /// Run merges a row_span x column_span block of a plain grid, whose top
    /// left cell is at, into one logical cell (table_structure.rs edit,
    /// merge_cells): the other cells' content moves into the top left cell in
    /// row-major order, each row of the block keeps its first cell, spanning
    /// the block's columns (w:gridSpan), and a block of several rows is a
    /// vertical merge (w:vMerge restart, then continue). Spans count grid
    /// columns and rows; in a plain grid a cell's position is its grid
    /// column. Direct only.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// lastElement returns n's last element child, or nil.
pub(crate) fn last_element(n: Node) -> Option<Node> {
    todo!()
}
