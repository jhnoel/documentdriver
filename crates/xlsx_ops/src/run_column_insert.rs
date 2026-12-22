use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ColumnInsert is column.insert.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ColumnInsert {
    #[tag(json = "at", doc = "One column: Budget!C:C.")]
    pub at: ColsAddress,
    #[tag(json = "position", doc = "Insert before or after at.", enum_ = "before,after")]
    pub position: Position,
    #[tag(json = "count", doc = "How many columns.", default_ = "1")]
    pub count: Option<i64>,
}

impl Spec for ColumnInsert {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opColumnInsert is column.insert's entry in the operation table.
// PORT: the Go variable opColumnInsert (run_column_insert.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_column_insert() -> OpDef {
    todo!()
}

impl ColumnInsert {
    /// Run is shift.Apply with the insert (designer-owned glue, structural.go).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
