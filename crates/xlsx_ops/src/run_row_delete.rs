use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RowDelete is row.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RowDelete {
    #[tag(json = "at", doc = "The rows: Budget!5:7.")]
    pub at: RowsAddress,
}

impl Spec for RowDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRowDelete is row.delete's entry in the operation table.
// PORT: the Go variable opRowDelete (run_row_delete.go:14); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_row_delete() -> OpDef {
    todo!()
}

impl RowDelete {
    /// Run is shift.Apply with the delete (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
