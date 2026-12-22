use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Deck {
    /// Properties returns the deck's core properties (coreprops.Read), by
    /// key: only the properties docProps/core.xml holds, empty when the deck
    /// has none. Core properties that cannot be read, or a property that
    /// cannot be read on its own, are left out with an omission whose Prop is
    /// the part name as the summary shows parts (/docProps/core.xml, or
    /// /_rels/.rels when the package relationships do not locate one part).
    pub fn properties(&self) -> (std::collections::BTreeMap<String, String>, Vec<Omission>) {
        todo!()
    }
}
