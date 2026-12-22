use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DeleteColumns is column.delete (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct DeleteColumns {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "count")]
    pub count: Whole,
}

impl Spec for DeleteColumns {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opColumnDelete is column.delete's entry in the operation table.
// PORT: the Go variable opColumnDelete (run_column_delete.go:10); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_column_delete() -> OpDef {
    todo!()
}

impl DeleteColumns {
    /// Run deletes count grid columns of a plain grid from the column at
    /// (table_structure.rs edit, delete_columns): each row's cells in them and
    /// their w:gridCol; a table keeps at least one column. Direct only.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
