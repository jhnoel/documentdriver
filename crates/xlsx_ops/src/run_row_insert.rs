use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RowInsert is row.insert.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RowInsert {
    #[tag(json = "at", doc = "One row: Budget!5:5.")]
    pub at: RowsAddress,
    #[tag(json = "position", doc = "Insert before or after at.", enum_ = "before,after")]
    pub position: Position,
    #[tag(json = "count", doc = "How many rows.", default_ = "1")]
    pub count: Option<i64>,
}

impl Spec for RowInsert {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRowInsert is row.insert's entry in the operation table.
// PORT: the Go variable opRowInsert (run_row_insert.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_row_insert() -> OpDef {
    todo!()
}

impl RowInsert {
    /// Run is shift.Apply with the insert (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
