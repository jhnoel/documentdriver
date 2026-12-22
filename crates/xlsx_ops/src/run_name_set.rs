use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NameSet is name.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct NameSet {
    #[tag(json = "at", doc = "The name: name:Tax_Rate or name:Budget!Local.")]
    pub at: NameAddress,
    #[tag(json = "refers_to", doc = "What it refers to, as a formula.", chars = "xml")]
    pub refers_to: String,
}

impl Spec for NameSet {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opNameSet is name.set's entry in the operation table.
// PORT: the Go variable opNameSet (run_name_set.go:17); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_name_set() -> OpDef {
    todo!()
}

impl NameSet {
    /// Run (chunk G14): not_found for the name; it replaces the
    /// definedName's text with the stored formula, keeping its attributes,
    /// and marks values. Changed: the name.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
