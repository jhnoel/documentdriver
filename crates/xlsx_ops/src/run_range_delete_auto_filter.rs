use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeDeleteAutoFilter is range.delete_auto_filter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeDeleteAutoFilter {
    #[tag(json = "at", doc = "The sheet whose filter goes, sheet:Budget, or a range that holds the filter's: Budget!A1:D20.")]
    pub at: TextScope,
}

impl Spec for RangeDeleteAutoFilter {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeDeleteAutoFilter is range.delete_auto_filter's entry in the
/// operation table.
// PORT: the Go variable opRangeDeleteAutoFilter (run_range_delete_auto_filter.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_delete_auto_filter() -> OpDef {
    todo!()
}

impl RangeDeleteAutoFilter {
    /// Run removes the sheet's autoFilter when its range lies inside at (a
    /// sheet address holds any, its range parsing or not); a filter that
    /// meets at but is not inside it is operation_failed at at (detail the
    /// filter's range), and one outside at, or none, is a no-op. A filter
    /// with criteria is operation_failed (filterCriteriaRefusal). The
    /// _xlnm._FilterDatabase name is kept, as Excel keeps it. Changed: the
    /// filter's range (the sheet's when it does not parse).
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
