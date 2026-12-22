use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Sheet {
    /// Without returns a copy of s that does not store the cell at k: the
    /// sheet as it would be with that one cell removed, its other cells,
    /// rows and deletions as they are. s is not changed; the copy shares
    /// nothing it could change in s. It returns s itself when s stores no
    /// cell at k.
    pub fn without(self: &Rc<Self>, k: &Key) -> Option<Rc<Sheet>> {
        todo!()
    }
}
