use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ColumnDelete is column.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ColumnDelete {
    #[tag(json = "at", doc = "The columns: Budget!C:E.")]
    pub at: ColsAddress,
}

impl Spec for ColumnDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opColumnDelete is column.delete's entry in the operation table.
// PORT: the Go variable opColumnDelete (run_column_delete.go:14); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_column_delete() -> OpDef {
    todo!()
}

impl ColumnDelete {
    /// Run is shift.Apply with the delete (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
