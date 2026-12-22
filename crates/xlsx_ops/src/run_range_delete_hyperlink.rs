use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeDeleteHyperlink is range.delete_hyperlink.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeDeleteHyperlink {
    #[tag(json = "at", doc = "The cell or area whose hyperlinks go: Budget!A1:D10.")]
    pub at: RangeAddress,
}

impl Spec for RangeDeleteHyperlink {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeDeleteHyperlink is range.delete_hyperlink's entry in the operation table.
// PORT: the Go variable opRangeDeleteHyperlink (run_range_delete_hyperlink.go:9); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_delete_hyperlink() -> OpDef {
    todo!()
}

impl RangeDeleteHyperlink {
    /// Run removes every hyperlink whose range lies inside at; one whose
    /// range crosses at is operation_failed (LinksInside), and a range with
    /// none inside is a no-op. An emptied hyperlinks element is removed. A
    /// relationship a removed link named that nothing else in the sheet
    /// names any more is removed. Changed: the range.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
