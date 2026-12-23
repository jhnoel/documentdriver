use crate::*;
use ooxml_tree::{ScanNode, ScanStack};
use std::borrow::Cow;

/// link_rid returns the relationship id (r:id) of element n, its namespace
/// scope pushed on ns; "" for none (a hyperlink inside the workbook).
pub fn link_rid<'n>(ns: &ScanStack, n: ScanNode<'n>) -> Cow<'n, str> {
    ns.attr_ns(n, NS_REL, "id")
        .or_else(|| ns.attr_ns(n, NS_REL_STRICT, "id"))
        .unwrap_or_default()
}

/// pivot_source reports whether n names a pivot cache's source by sheet or
/// name: a worksheetSource, or a consolidation's rangeSet, in this
/// workbook (one with a relationship is in another).
pub fn pivot_source(ns: &ScanStack, n: ScanNode) -> bool {
    matches!(n.local(), "worksheetSource" | "rangeSet") && link_rid(ns, n).is_empty()
}
