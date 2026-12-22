use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Registry {
    /// InsertAfter returns the element a new block inserted after anchor goes
    /// after: anchor itself, or the last block an earlier insertion after it
    /// (or after one of those) placed, as long as each is still anchor's
    /// sibling.
    pub fn insert_after(&self, anchor: Node) -> Node {
        todo!()
    }

    /// NoteInsertedAfter records that block n was inserted after anchor.
    pub fn note_inserted_after(&self, anchor: Node, n: Node) {
        todo!()
    }
}
