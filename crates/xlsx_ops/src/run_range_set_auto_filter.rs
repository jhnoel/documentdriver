use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeSetAutoFilter is range.set_auto_filter. Its fields are those of
/// read's auto_filter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeSetAutoFilter {
    #[tag(json = "at", doc = "The filter's range, its header row first: Budget!A1:D20 (as read shows it in auto_filter).")]
    pub at: RangeAddress,
    #[tag(json = "columns", plan = "optional", doc = "The filter's criteria as read shows them: [{\"column\":\"B\",\"values\":[\"East\"]}]. Criteria are read-only: given, they must be what read shows for the sheet's filter at the same range; left out, the stored criteria are kept.")]
    pub columns: Vec<FilterColumn>,
}

impl Spec for RangeSetAutoFilter {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// FilterColumn is one filtered column of an auto_filter, as read shows
/// it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct FilterColumn {
    #[tag(json = "column", doc = "The column's letter on the sheet: B.")]
    pub column: String,
    #[tag(json = "values", plan = "optional", doc = "The values shown, as stored.")]
    pub values: Vec<String>,
    #[tag(json = "blank", doc = "Blank cells are shown too.")]
    pub blank: Option<bool>,
    #[tag(json = "custom", plan = "optional", doc = "One or two conditions: [{\"operator\":\"greater_than\",\"value\":\"100\"}].")]
    pub custom: Vec<CustomFilter>,
    #[tag(json = "and", doc = "Both conditions must hold (else either).")]
    pub and: Option<bool>,
}

/// CustomFilter is one custom condition of a filtered column.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CustomFilter {
    #[tag(json = "operator", doc = "equal, less_than, less_than_or_equal, not_equal, greater_than_or_equal or greater_than.")]
    pub operator: String,
    #[tag(json = "value", doc = "The value compared, as stored (* and ? are wildcards).")]
    pub value: String,
}

/// opRangeSetAutoFilter is range.set_auto_filter's entry in the
/// operation table.
// PORT: the Go variable opRangeSetAutoFilter (run_range_set_auto_filter.go:35); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_set_auto_filter() -> OpDef {
    todo!()
}

impl RangeSetAutoFilter {
    /// Run sets the sheet's autoFilter to at. A filter already at at is a
    /// no-op when columns is left out or shows as the stored criteria
    /// (sheet.ShowAutoFilter), and operation_failed at columns otherwise:
    /// nothing is written, the defined name included. Otherwise columns
    /// must be empty (operation_failed at columns), the current filter must
    /// have no criteria (AutoFilter.Criteria: operation_failed at at,
    /// detail the filter) and at must not meet a table (operation_failed,
    /// detail the table); the autoFilter is written at at (MovedAutoFilter:
    /// a moved one keeps its own attributes and drops its button settings
    /// and sort state), and the sheet's _xlnm._FilterDatabase name is set to
    /// it (edit.SetFilterDatabase). A filter that cannot be read is
    /// unreadable_target at at. Changed: at, and the name when it changed.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
