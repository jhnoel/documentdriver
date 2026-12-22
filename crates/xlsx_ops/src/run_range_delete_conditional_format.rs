use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RangeDeleteConditionalFormat is range.delete_conditional_format.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeDeleteConditionalFormat {
    #[tag(json = "at", doc = "The cells whose conditional formats go: Budget!A1:D10, or several areas with the sheet once, Budget!B2:B20 D2.")]
    pub at: SqrefAddress,
}

impl Spec for RangeDeleteConditionalFormat {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRangeDeleteConditionalFormat is range.delete_conditional_format's
/// entry in the operation table.
// PORT: the Go variable opRangeDeleteConditionalFormat (run_range_delete_conditional_format.go:12); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_range_delete_conditional_format() -> OpDef {
    todo!()
}

impl RangeDeleteConditionalFormat {
    /// Run removes every conditional format whose areas lie inside at's
    /// (CondFormatsInside; read-only rules and markup the tool does not model
    /// go too); one crossing at, a pivot table's, or cells of an
    /// extension-list (x14) conditional format in at are operation_failed,
    /// and a range with none inside is a no-op. The dxfs entries the rules
    /// named stay (other formats may name them). Changed: each area.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
