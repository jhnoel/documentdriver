use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The first chunk of a small source holds as many nodes as it can have
/// (nodeBound), so that a small fragment wastes almost nothing: the edit
/// core parses one per copy, and create one per run, and a chunk keeps
/// all its nodes alive while one of them is. Later chunks, and the first
/// of a large source, hold slabMax nodes.
pub(crate) const SLAB_MAX: i64 = 1024;

/// bytes: a source this large or smaller is bounded first
pub(crate) const SLAB_SMALL: i64 = 16384;

/// slab hands out the nodes of one parse.
#[derive(Clone, Default)]
pub(crate) struct Slab {
    /// the current chunk; its unused tail is free
    pub(crate) chunk: Vec<Node>,
    /// size of the chunk after this one
    pub(crate) next: i64,
}

/// newSlab returns the slab for parsing src.
pub(crate) fn new_slab(src: &str) -> Slab {
    todo!()
}

/// nodeBound is at least the number of nodes src parses into, when it
/// parses: each node but text starts with a "<" that does not start an
/// end tag, and each text node starts the source or follows a ">".
pub(crate) fn node_bound(src: &str) -> i64 {
    todo!()
}

impl Slab {
    /// newNode returns a zeroed node from s.
    pub(crate) fn new_node(&mut self) -> Node {
        todo!()
    }
}
