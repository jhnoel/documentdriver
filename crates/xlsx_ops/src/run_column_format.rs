use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ColumnFormat is column.format.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct ColumnFormat {
    #[tag(json = "at", doc = "The columns: Budget!C:E.")]
    pub at: ColsAddress,
    #[tag(json = "width", doc = "Column width in characters, 0 to 255.")]
    pub width: Option<f64>,
    #[tag(json = "hidden", doc = "Hide (true) or show (false) the columns.")]
    pub hidden: Option<bool>,
}

impl Spec for ColumnFormat {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opColumnFormat is column.format's entry in the operation table.
// PORT: the Go variable opColumnFormat (run_column_format.go:11); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_column_format() -> OpDef {
    todo!()
}

impl ColumnFormat {
    /// Run (chunk G7) rewrites the sheet's cols element (Sheet.Element,
    /// SetElement): the col runs covering the columns are split at the
    /// range's ends so that the columns have runs of their own, which get
    /// width with customWidth="1" or hidden (a run that already has
    /// them is kept whole, and nothing is written when no column changes); other runs and their attributes
    /// are kept as they are; a missing cols element is created. Runs stay
    /// sorted and disjoint.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
