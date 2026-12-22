use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SplitCell is cell.split (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SplitCell {
    #[tag(json = "at")]
    pub at: String,
}

impl Spec for SplitCell {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCellSplit is cell.split's entry in the operation table.
// PORT: the Go variable opCellSplit (run_cell_split.go:13); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_cell_split() -> OpDef {
    todo!()
}

impl SplitCell {
    /// Run splits a merged logical cell back into grid cells
    /// (table_structure.rs edit, split_cell): the cell and, for a vertical
    /// merge, each continuation below it lose their merge properties, and each
    /// gets an empty cell like it for every further grid column it spanned.
    /// Content stays in the cells that held it. A vertical continuation is
    /// refused (split its first cell), and so is a cell that is not merged.
    /// Direct only.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
