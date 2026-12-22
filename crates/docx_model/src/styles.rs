use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PropertyBag returns n's property container name (w:pPr, w:rPr, ...).
/// With original, a tracked property change's snapshot (w:pPrChange/w:pPr)
/// stands in for it, and a change without a snapshot gives nil.
pub fn property_bag(n: Node, name: &str, original: bool) -> Option<Node> {
    todo!()
}

impl Package {
    /// StylesPartName is the styles part beside the main document part.
    pub fn styles_part_name(&self) -> String {
        todo!()
    }

    /// SettingsPartName is the settings part beside the main document part
    /// ("word/settings.xml" for "word/document.xml").
    pub fn settings_part_name(&self) -> String {
        todo!()
    }
}
