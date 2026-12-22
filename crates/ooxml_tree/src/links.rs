use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Node {
    /// lastChild returns n's last child, or nil.
    pub(crate) fn last_child_(self) -> Option<Node> {
        todo!()
    }

    /// prevSibling returns the child of n's parent before n, or nil.
    pub(crate) fn prev_sibling_(self) -> Option<Node> {
        todo!()
    }

    /// link inserts the detached node c into n's children before ref, a child
    /// of n, or at the end when ref is nil.
    pub(crate) fn link(self, c: Node, ref_: impl Into<Option<Node>>) {
        todo!()
    }

    /// unlink detaches c, a child of n.
    pub(crate) fn unlink(self, c: Node) {
        todo!()
    }

    /// FirstChild returns n's first child, or nil.
    pub fn first_child(self) -> Option<Node> {
        todo!()
    }

    /// LastChild returns n's last child, or nil.
    pub fn last_child(self) -> Option<Node> {
        todo!()
    }

    /// NextSibling returns the child of n's parent after n, or nil.
    pub fn next_sibling(self) -> Option<Node> {
        todo!()
    }

    /// PrevSibling returns the child of n's parent before n, or nil.
    pub fn prev_sibling(self) -> Option<Node> {
        todo!()
    }
}
