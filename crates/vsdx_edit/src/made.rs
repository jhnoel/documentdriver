use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// madeEmpty reports whether n is a container this plan created (the
    /// core's created record, see core.Workspace.Created) that no longer
    /// holds an element: a Property section or a Connects element an
    /// earlier operation made for a row a later one removed. Removing it
    /// restores the bytes the input had, so a plan that makes and deletes
    /// the same thing writes nothing (docs/contract.md §4). A container the
    /// input had is never reported, even when empty.
    pub(crate) fn made_empty(&self, n: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// deleteConnectRows deletes the Connect rows of part, then each
    /// Connects element that held them when this plan created it and it is
    /// left empty (madeEmpty), so a connector glued and deleted again
    /// leaves no empty Connects behind.
    pub(crate) fn delete_connect_rows(&self, part: &str, rows: &[Node]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// deleteMadeShapes deletes shapes, the parent a deleted shape was
    /// removed from, when it is the page's own Shapes (a child of root)
    /// that this plan created and that is left empty (madeEmpty): the
    /// Shapes an object.add made on a page that had none, so a plan that
    /// adds a shape to an empty page and deletes it writes nothing. A
    /// group's Shapes is left alone: the group stays a group.
    pub(crate) fn delete_made_shapes(&self, part: &str, root: Node, shapes: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
