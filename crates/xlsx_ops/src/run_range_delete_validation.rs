use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeDeleteValidation is range.delete_validation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeDeleteValidation {
    #[tag(json = "at", doc = "The cells whose data validations go: Budget!A1:D10, or several areas with the sheet once, Budget!A2:A10 C2.")]
    pub at: SqrefAddress,
}

impl Spec for RangeDeleteValidation {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeDeleteValidation is range.delete_validation's entry in the operation table.
// PORT: the Go variable opRangeDeleteValidation (run_range_delete_validation.go:9); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_delete_validation() -> OpDef {
    todo!()
}

impl RangeDeleteValidation {
    /// Run removes every data validation whose areas lie inside at's
    /// (ValidationsInside; one holding markup the tool does not model goes
    /// too), count kept right and an emptied element removed; one crossing
    /// at, or cells of an extension-list (x14) validation in at, is
    /// operation_failed, and a range with none inside is a no-op. Changed:
    /// each area.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
