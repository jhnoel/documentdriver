use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrGlued reports a group that a Connect row names: ungrouping it
    /// would leave that glue pointing at a removed shape.
    pub fn err_glued = "vsdx edit: the group is glued to or glued from"
}

impl Workspace {
    /// GroupShapes wraps the shapes at addrs, all children of one Shapes
    /// element (the page's or one group's), in a new group: frag is the
    /// group's Shape element (its cells, no ID and an empty Shapes child),
    /// inserted just after the frontmost of the shapes, with the next free
    /// ID; the shapes then move into its Shapes in their paint order,
    /// bytes unchanged. The shapes keep their IDs, so their addresses and
    /// any Connect rows stay valid; their cells are the caller's to rewrite
    /// into the group's space. It returns the group's address. A shape
    /// named twice, shapes of different containers or pages, and a missing
    /// shape are errors.
    pub fn group_shapes(&self, addrs: &[String], frag: &[u8]) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// Ungroup moves the children of the group at shape, bytes unchanged
    /// and in paint order, into the group's container where the group was
    /// (where each stood before, whitespace around it included, when this
    /// plan made the group from exactly these shapes), and removes the
    /// group. Their cells are the caller's to rewrite into
    /// the container's space. It returns the children's addresses in paint
    /// order. A group that a Connect row names (ErrGlued), a shape that is
    /// not a group and a missing shape are errors.
    pub fn ungroup(&self, shape: &str) -> std::result::Result<Vec<String>, gostd::Error> {
        todo!()
    }
}
