use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Resolver {
    /// Text returns the Text element s shows and its origin: its own, or its
    /// master shape's when it has none (format notes section 4). nil when
    /// neither has one. Chunk H3.
    pub fn text(&self, s: Option<&Shape>) -> (Option<Node>, Origin) {
        todo!()
    }
}

/// textChild returns the direct Text child of the shape's node, or nil
/// when the shape has no sheet, no node or no Text child. Chunk H3.
pub(crate) fn text_child(s: Option<&Shape>) -> Option<Node> {
    todo!()
}
