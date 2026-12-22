use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// MarkImplied marks element n as made by an operation as a side effect.
    pub fn mark_implied(&self, n: Node) {
        todo!()
    }

    /// Implied reports whether element n is marked implied (MarkImplied) and
    /// was not set explicitly since.
    pub fn implied(&self, n: Node) -> bool {
        todo!()
    }

    /// ClearImplied removes n's implied mark: an operation set it explicitly.
    pub fn clear_implied(&self, n: Node) {
        todo!()
    }
}
