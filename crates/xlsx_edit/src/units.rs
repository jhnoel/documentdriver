use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Units is plan.Units for xlsx. No part is divided into units: a
/// worksheet is verified as a spliced part (its declared spans), and the
/// small parts the edit layer changes (workbook, styles, tables, content
/// types, relationships) are declared as wholes through the edit core.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Units {
}

impl Units {
    /// HasUnits implements plan.Units.
    pub fn has_units(self, _arg0: Document) -> bool {
        todo!()
    }

    /// IsUnit implements plan.Units.
    pub fn is_unit(self, _arg0: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// Describe implements plan.Units.
    pub fn describe(self, e: impl Into<Option<Node>>) -> String {
        todo!()
    }
}

/// worksheetOrder is the slot of each x:CT_Worksheet child, from the
/// generated schema table.
// PORT: the Go variable worksheetOrder (units.go:28); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn worksheet_order() -> Rc<dyn Fn() -> std::collections::BTreeMap<String, i64>> {
    todo!()
}

/// worksheetRank returns the schema slot of worksheet child local.
pub(crate) fn worksheet_rank(local: &str) -> Option<i64> {
    todo!()
}

/// cellOrder is x:CT_Cell's child order (f, v, is, extLst).
// PORT: the Go variable cellOrder (units.go:48); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn cell_order() -> Rc<dyn Fn() -> Vec<String>> {
    todo!()
}

/// cellRank returns the slot of a <c> child, -1 for one the schema does
/// not list.
pub(crate) fn cell_rank(local: &str) -> i64 {
    todo!()
}
