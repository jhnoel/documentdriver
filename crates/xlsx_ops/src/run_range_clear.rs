use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeClear is range.clear.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeClear {
    #[tag(json = "at", doc = "The range: Budget!A1:D10, whole rows Budget!5:7 or columns Budget!C:E.")]
    pub at: RangeAddress,
}

impl Spec for RangeClear {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeClear is range.clear's entry in the operation table.
// PORT: the Go variable opRangeClear (run_range_clear.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_clear() -> OpDef {
    todo!()
}

impl RangeClear {
    /// Run clears each existing cell of the range (Sheet.Each, then
    /// Sheet.ClearCell) (chunk G3). Refusals: a range that holds part of a
    /// multi-cell array or spill without all of it is operation_failed (path
    /// at); a range in a table's header row is allowed (the header text is
    /// the table's column name: refused, decision 13, path at). Changed: the
    /// range, clipped to the sheet's used range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
