use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// styleCounts is what styles.xml says the sheets may index.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct StyleCounts {
    /// -1 unknown
    pub(crate) cell_xfs: i64,
    /// dxfs is the number of dxfs entries (sml.Entries; 0 when the list
    /// is absent), -1 when it is unknown: the part cannot be read, or the
    /// list holds an mc:AlternateContent whose branches differ.
    pub(crate) dxfs: i64,
}

/// nonEmpty are the style lists Excel needs at least one entry in (dxfs may
/// be empty: Excel writes it so).
pub(crate) static NON_EMPTY: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("borders", true),
    ("cellStyleXfs", true),
    ("cellXfs", true),
    ("fills", true),
    ("fonts", true),
    ("numFmts", true),
]));

impl Checker {
    /// checkStyles reads styles.xml (a small part, as a tree) and checks the
    /// lists the gate cares about: the cellXfs count, the ids each xf holds
    /// against the lists they index, and the counts and emptiness of lists.
    pub(crate) fn check_styles(&self, name: &str) -> StyleCounts {
        todo!()
    }
}
