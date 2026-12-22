use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrDifferentParent is returned (wrapped, with both addresses) when
    /// a reorder names an anchor in a different Shapes parent than the
    /// shape being moved: reorder never moves a shape into another group.
    pub fn err_different_parent = "vsdx edit: different parent"
}

impl Workspace {
    /// ReorderShape moves the shape at at in paint order within its own
    /// Shapes parent: to "front" (last, painted on top), "back" (first),
    /// or immediately before or after the shape at to (position "before"
    /// or "after"). It returns whether the shape moved: a move to where
    /// the shape already stands changes and declares nothing. A shape or
    /// anchor the page does not have is an ErrNotFound error, an anchor in
    /// another parent (or on another page) is an ErrDifferentParent error,
    /// and a page part that cannot be read is an Unreadable error.
    pub fn reorder_shape(&self, at: &str, to: &str, position: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }
}
