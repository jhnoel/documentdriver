use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// table.add's and table.delete's rules. A table's name follows the
/// defined-name rules (validDefinedName), as Excel's does.
// PORT: the Go variable tableAddRules (rules_tables.go:8); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn table_add_rules() -> Vec<Rule> {
    todo!()
}

/// tableDeleteRules are table.delete's rules (none: any table address
/// is accepted).
// PORT: the Go variable tableDeleteRules (rules_tables.go:24); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn table_delete_rules() -> Vec<Rule> {
    todo!()
}
