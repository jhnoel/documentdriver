use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// groupAnchor is where one shape a group the plan made took in stood
/// before: the shape, and the nodes (any kind, whitespace included)
/// that followed and preceded it in its container; nil at either end.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct GroupAnchor {
    pub(crate) shape: Node,
    pub(crate) next: Option<Node>,
    pub(crate) prev: Option<Node>,
}

impl Workspace {
    /// noteGrouped records, before GroupShapes moves them, where the shapes
    /// nodes stand in their container, for the group g it makes.
    pub(crate) fn note_grouped(&self, g: Node, nodes: &[Node]) {
        todo!()
    }

    /// sameGrouped reports whether kids, in paint order, are exactly the
    /// shapes the plan grouped into g.
    pub(crate) fn same_grouped(&self, g: Node, kids: &[Node]) -> bool {
        todo!()
    }

    /// ungroupPos returns where Ungroup moves the i-th child of g (of kids,
    /// in paint order), the children being moved last first: when same
    /// (sameGrouped), where it stood before g was made, before the node
    /// that followed it or else just after the node that preceded it, when
    /// that node is in g's container now; otherwise before the child
    /// placed just before it in this loop, or before g for the last.
    pub(crate) fn ungroup_pos(&self, g: Node, kids: &[Node], i: i64, same: bool) -> ooxml_edit::Position {
        todo!()
    }
}
