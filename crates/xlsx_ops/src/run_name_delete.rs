use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NameDelete is name.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct NameDelete {
    #[tag(json = "at", doc = "The name: name:Tax_Rate or name:Budget!Local.")]
    pub at: NameAddress,
}

impl Spec for NameDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opNameDelete is name.delete's entry in the operation table.
// PORT: the Go variable opNameDelete (run_name_delete.go:9); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_name_delete() -> OpDef {
    todo!()
}

impl NameDelete {
    /// Run (chunk G15): not_found for the name; it removes the definedName
    /// (and an emptied definedNames, R7) and marks values. Deleted: the
    /// name.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
