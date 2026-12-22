use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Document {
    /// Color resolves a stored colour V: "#RRGGBB" through vsd.Color; a
    /// decimal index through the document's Colors, then vsd.BuiltinColor for
    /// 0 to 23. ok is false for "Themed", an index neither holds, and
    /// anything else; the caller omits the colour with the reason. Chunk D4.
    pub fn color(&self, v: &str) -> Option<String> {
        todo!()
    }
}
