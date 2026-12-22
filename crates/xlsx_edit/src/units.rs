use ooxml_tree::Document;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::sync::LazyLock;

/// Units is plan.Units for xlsx. No part is divided into units: a
/// worksheet is verified as a spliced part (its declared spans), and the
/// small parts the edit layer changes (workbook, styles, tables, content
/// types, relationships) are declared as wholes through the edit core.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Units;

impl plan::Units for Units {
    /// HasUnits implements plan.Units.
    fn has_units(&self, _: Document) -> bool {
        false
    }

    /// IsUnit implements plan.Units.
    fn is_unit(&self, _: Node) -> bool {
        false
    }

    /// Describe implements plan.Units.
    fn describe(&self, e: Node) -> String {
        e.name().to_string()
    }
}

/// worksheetOrder is the slot of each x:CT_Worksheet child, from the
/// generated schema table.
pub(crate) fn worksheet_order() -> &'static BTreeMap<String, i64> {
    static ORDER: LazyLock<BTreeMap<String, i64>> = LazyLock::new(|| {
        let mut out = BTreeMap::new();
        for (k, names) in ooxml_schema::child_order("x:CT_Worksheet")
            .unwrap_or_default()
            .iter()
            .enumerate()
        {
            for n in names.iter() {
                if let Some(local) = n.strip_prefix("x:").filter(|l| !l.is_empty()) {
                    out.insert(local.to_string(), k as i64);
                }
            }
        }
        out
    });
    &ORDER
}

/// worksheetRank returns the schema slot of worksheet child local.
pub(crate) fn worksheet_rank(local: &str) -> Option<i64> {
    worksheet_order().get(local).copied()
}

/// cellOrder is x:CT_Cell's child order (f, v, is, extLst).
pub(crate) fn cell_order() -> &'static [String] {
    static ORDER: LazyLock<Vec<String>> = LazyLock::new(|| {
        let order = ooxml_schema::child_order("x:CT_Cell").unwrap_or_default();
        order
            .iter()
            .flat_map(|names| names.iter())
            .map(|n| n.strip_prefix("x:").unwrap_or(n).to_string())
            .collect()
    });
    &ORDER
}

/// cellRank returns the slot of a <c> child, -1 for one the schema does
/// not list.
pub(crate) fn cell_rank(local: &str) -> i64 {
    cell_order()
        .iter()
        .position(|n| *n == local)
        .map_or(-1, |i| i as i64)
}
