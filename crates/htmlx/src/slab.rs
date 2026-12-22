use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// entries in the first chunk of a slab
pub(crate) const FIRST_CHUNK: i64 = 8;

/// capacity of an element's first slice of children
pub(crate) const FIRST_KIDS: i64 = 4;

/// nodes in a full chunk (88 bytes each, 4,048 in all)
pub(crate) const NODE_CHUNK: i64 = 46;

/// child pointers in a full chunk
pub(crate) const KID_CHUNK: i64 = 512;

/// attributes in a full chunk (32 bytes each)
pub(crate) const ATTR_CHUNK: i64 = 128;

/// slab hands out entries of type T from chunks of at most limit entries
/// (a request for more gets a chunk of its own size).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Slab<T> {
    pub(crate) chunk: Vec<T>,
    pub(crate) limit: i64,
}

impl<T: Clone + 'static> Slab<T> {
    /// take returns n zeroed entries with capacity n, starting a new chunk
    /// when the current one has fewer than n left.
    pub(crate) fn take(&mut self, n: i64) -> Vec<T> {
        todo!()
    }
}

impl H5 {
    /// node returns a new node from the builder's node slab.
    pub(crate) fn node(&mut self, n: &Node) -> Rc<Node> {
        todo!()
    }

    /// appendKid appends k to the children of p. The first child starts a
    /// slice of firstKids from the children slab, and a full slice moves to
    /// one twice its size there, until it outgrows a quarter of a chunk and
    /// grows as append grows it.
    pub(crate) fn append_kid(&mut self, p: &Node, k: &Rc<Node>) {
        todo!()
    }

    /// appendText adds text to n, merging it into a trailing text node.
    pub(crate) fn append_text(&mut self, n: &Node, s: &str, off: i64) {
        todo!()
    }
}

impl Tokenizer {
    /// attrs returns a copy of a in the tokenizer's attribute slab, or nil
    /// for no attributes.
    pub(crate) fn attrs(&self, a: &[Attr]) -> Vec<Attr> {
        todo!()
    }
}
