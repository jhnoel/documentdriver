use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DeleteRows is row.delete (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct DeleteRows {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "count")]
    pub count: Whole,
}

impl Spec for DeleteRows {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRowDelete is row.delete's entry in the operation table.
// PORT: the Go variable opRowDelete (run_row_delete.go:10); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_row_delete() -> OpDef {
    todo!()
}

impl DeleteRows {
    /// Run deletes count rows of a plain grid from the row at
    /// (table_structure.rs edit, delete_rows); a table keeps at least one
    /// row. Tracked, each is a tracked row deletion with its content deleted,
    /// and a row the author inserted goes outright; direct, the rows are
    /// removed.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
