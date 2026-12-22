use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// record notes nodes as created in part, elements only.
    pub(crate) fn record(&self, part: &str, nodes: &[Node]) {
        todo!()
    }

    /// Created reports whether element n was created by this workspace: n or
    /// one of its ancestors was inserted new by the core. An element that
    /// existed when the plan started reports false even after it was moved,
    /// renamed or had children added. See the type's notes for what the
    /// answer may be used for: write-set verification, id assignment and
    /// removing what this plan made once nothing uses it, never choosing which
    /// revisions to accept.
    pub fn created(&self, n: Node) -> bool {
        todo!()
    }

    /// Made reports whether element n is one the plan made: it was inserted
    /// new by the core, or lies inside an element that was, and it was not
    /// moved there from the document. Unlike Created, an element of the
    /// input that a verb moved into a new element (Move or a handle move
    /// into a new group, Wrap, the new half of SplitAt) reports false, and
    /// an element the plan made reports true wherever it is moved. Result
    /// builders use it to tell a unit the plan created from one the input
    /// held at the same address.
    pub fn made(&self, n: Node) -> bool {
        todo!()
    }

    /// notePlaced records, before a verb moves each element of nodes to a
    /// new parent, whether the plan had made it (Made), so that the move
    /// does not change the answer.
    pub(crate) fn note_placed(&self, nodes: &[Node]) {
        todo!()
    }

    /// CreatedIn returns the elements the core created in part that are still
    /// in its tree, outermost only (an element whose ancestor is also listed is
    /// left out), in creation order. Elements created and later removed are
    /// left out.
    pub fn created_in(&self, part: &str) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }
}

/// attached reports whether n is in doc's tree.
pub(crate) fn attached(doc: Document, n: Node) -> bool {
    todo!()
}

impl Handle {
    /// Created reports whether element n was created by this plan (see
    /// Workspace.Created).
    pub fn created(&self, n: Node) -> bool {
        todo!()
    }
}

impl Workspace {
    /// noteCopy records that element c was made from element src and, when
    /// deep and their subtrees have the same elements by name in document
    /// order, each descendant of c from its counterpart in src.
    pub(crate) fn note_copy(&self, c: impl Into<Option<Node>>, src: impl Into<Option<Node>>, deep: bool) {
        todo!()
    }
}

/// elementsOf returns n and its descendant elements in document order.
pub(crate) fn elements_of(n: Node) -> Vec<Node> {
    todo!()
}

impl Workspace {
    /// RecordCopy records that element c, built by a format layer from the
    /// bytes of element src (a property snapshot, rebuilt properties), is a
    /// copy of it, and each descendant of c a copy of its counterpart when
    /// the two subtrees have the same elements. Use it only for a true copy:
    /// the gate lets a copy keep its source's faults.
    pub fn record_copy(&self, c: impl Into<Option<Node>>, src: impl Into<Option<Node>>) {
        todo!()
    }

    /// RecordCopies records that the element children of parent, built from
    /// the bytes of the elements from in order (properties rebuilt without
    /// some of their children), are copies of them, each with its
    /// descendants. It records nothing when the counts differ.
    pub fn record_copies(&self, parent: Node, from: &[Node]) {
        todo!()
    }

    /// SourceOf returns the element n was copied or split from, or nil when n
    /// was not made as a copy (it existed in the input, or was parsed or
    /// placed fresh). The source may itself be a copy; follow the chain to an
    /// element of the input.
    pub fn source_of(&self, n: Node) -> Option<Node> {
        todo!()
    }
}
