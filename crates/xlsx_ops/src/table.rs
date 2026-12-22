use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Ops is the operation table: the xlsx v1 operations of the draft
/// contract (docs/xlsx-contract-draft.md, §3), in its order. Each entry
/// is defined in its own run_<name>.go.
// PORT: the Go variable Ops (table.go:6); use a LazyLock or thread_local if building it per call costs.
pub fn ops() -> Vec<OpDef> {
    todo!()
}
