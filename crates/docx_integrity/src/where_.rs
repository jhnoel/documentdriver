use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Findings {
    /// Where returns where an occurrence's element is, for a reader of the
    /// part's bytes: the element's name as the part writes it (w:ins) and the
    /// byte offset in the part where its start tag begins. node is an index
    /// from Instance.Nodes. ok is false when the part was not kept, has no
    /// such element, or was parsed rewritten (transcoded, or a fault
    /// corrected), so that offsets in it are not offsets in the part.
    pub fn where_(&self, part: &str, node: i64) -> Option<(String, i64)> {
        todo!()
    }
}
