use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Ops is the operation table: the 43 operations of the agent contract
/// (docs/contract.md, section 3), in its order. Each entry is defined in
/// its own file, run_<name>.go, with the operation's Spec and Run, so that
/// a change to an operation touches that file only.
// PORT: the Go variable Ops (table.go:7); use a LazyLock or thread_local if building it per call costs.
pub fn ops() -> Vec<OpDef> {
    todo!()
}

impl OpDef {
    /// Description is the operation's description.
    pub fn description(&self) -> String {
        todo!()
    }
}
