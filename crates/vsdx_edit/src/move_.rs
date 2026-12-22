use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MovedEnd is one connector end a move left off its glue: the
/// connector's address (its first shape with its stored ID), its
/// stored ID, and whether it is the begin (BeginX) or the end (EndX).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MovedEnd {
    pub connector: String,
    pub id: u32,
    pub begin: bool,
}

impl MovedEnd {
    /// String returns the end as the stale detail names it:
    /// "<connector address> begin" or "<connector address> end".
    pub fn string(&self) -> String {
        todo!()
    }
}

impl Workspace {
    /// MoveShape writes cells to the shape at shape (as SetCells does) and
    /// returns the connector ends that the move leaves stale, in Connect
    /// document order: a BeginX or EndX Connect whose connector and whose
    /// glue target move differently, that is, exactly one of them is the
    /// shape or inside it. A connector and its target inside one moved
    /// group keep their relative geometry and are not stale. An empty
    /// cells writes nothing, returns no stale ends, and declares nothing.
    /// A missing shape is an ErrNotFound error.
    pub fn move_shape(&self, shape: &str, cells: &[EditCell]) -> std::result::Result<Vec<MovedEnd>, gostd::Error> {
        todo!()
    }
}

/// moveStaleEnds returns the ends a move of target leaves stale: for
/// each Connect of the page with a BeginX or EndX FromCell, the end
/// when exactly one of the connector and the glue target is target or
/// inside it. Shape lookup is the cached
/// shape index and ancestry is the parent chain, so no walk of the
/// moved subtree is made.
pub(crate) fn move_stale_ends(root: Node, idx: &ShapeIndex, target: Node, page_addr: &str) -> Vec<MovedEnd> {
    todo!()
}

/// moveEnd is one end of one connector, for deduplication.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct MoveEnd {
    pub(crate) id: u32,
    pub(crate) begin: bool,
}

/// moveInside reports whether node is target or inside it, by walking
/// the parent chain, bounded at 512 steps (the tokenizer's depth cap).
pub(crate) fn move_inside(node: impl Into<Option<Node>>, target: Node) -> bool {
    todo!()
}

/// moveAddr returns the address of the first shape with stored ID id
/// ("page0/s3"), the shape moveStaleEnds looked up.
pub(crate) fn move_addr(page_addr: &str, id: u32) -> String {
    todo!()
}
