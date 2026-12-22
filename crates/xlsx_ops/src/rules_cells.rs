use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// range.set's rules (designer-owned).
// PORT: the Go variable rangeSetRules (rules_cells.go:8); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn range_set_rules() -> Vec<Rule> {
    todo!()
}
