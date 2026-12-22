use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// name.add's and name.set's rules (designer-owned).
// PORT: the Go variable nameAddRules (rules_names.go:13); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn name_add_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable nameSetRules (rules_names.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn name_set_rules() -> Vec<Rule> {
    todo!()
}

/// validDefinedName reports whether s is a name Excel accepts for a new
/// defined name. Built-in names (_xlnm.) are not written by plans.
pub(crate) fn valid_defined_name(s: &str) -> bool {
    todo!()
}

/// validRefersTo reports whether s is "=" and a formula whose stored form
/// validates (formula.Store, formula.Validate).
pub(crate) fn valid_refers_to(s: &str) -> bool {
    todo!()
}
