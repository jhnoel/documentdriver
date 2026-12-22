use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// row.format, column.format, cell.merge and cell.split rules (designer-owned).
// PORT: the Go variable rowFormatRules (rules_layout.go:7); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn row_format_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable columnFormatRules (rules_layout.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn column_format_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable mergeRules (rules_layout.go:23); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn merge_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable splitRules (rules_layout.go:28); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn split_rules() -> Vec<Rule> {
    todo!()
}

/// isArea reports whether a is a cell range spanning two or more cells.
pub(crate) fn is_area(a: &RangeAddress) -> bool {
    todo!()
}
