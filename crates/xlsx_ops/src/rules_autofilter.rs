use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// filterOperators are ST_FilterOperator's values in snake_case.
// PORT: the Go variable filterOperators (rules_autofilter.go:16); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn filter_operators() -> Vec<String> {
    todo!()
}

/// anyFilterColumn reports whether bad holds for one of o's columns.
pub(crate) fn any_filter_column(o: &RangeSetAutoFilter, bad: &mut dyn FnMut(&FilterColumn) -> bool) -> bool {
    todo!()
}

/// columnIn reports whether letter is a column of o's range.
pub(crate) fn column_in(o: &RangeSetAutoFilter, letter: &str) -> bool {
    todo!()
}

/// setAutoFilterRules are range.set_auto_filter's rules.
// PORT: the Go variable setAutoFilterRules (rules_autofilter.go:35); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn set_auto_filter_rules() -> Vec<Rule> {
    todo!()
}

/// deleteAutoFilterRules are range.delete_auto_filter's rules (none: any
/// range or sheet is accepted).
// PORT: the Go variable deleteAutoFilterRules (rules_autofilter.go:84); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn delete_auto_filter_rules() -> Vec<Rule> {
    todo!()
}
