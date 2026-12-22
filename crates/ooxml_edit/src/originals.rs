use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNotInput is returned when an original is asked of an element that
    /// did not come from the part as the plan opened it (one the plan built,
    /// parsed from a fragment or copied) and replaced none that did.
    pub fn err_not_input = "edit: element is not from the input"
}

impl Workspace {
    /// noteReplaced records that element n took the place of element old.
    pub(crate) fn note_replaced(&self, n: Node, old: Node) {
        todo!()
    }

    /// inputOf returns the element of the input that n is, or that n
    /// replaced (through any chain of replacements), and nil when there is
    /// none: an element is of the input when it was parsed with doc.
    pub(crate) fn input_of(&self, doc: Document, n: Node) -> Option<Node> {
        todo!()
    }
}

impl Handle {
    /// Original returns the bytes element n had in the input, start tag to
    /// end tag, and true: n's own when n is an element of the handle's part
    /// as the plan opened it (whatever the plan changed in it since), else
    /// those of the input element n took the place of through ReplaceWith.
    /// It returns false for an element the plan made that replaced nothing
    /// of the input.
    pub fn original(&self, n: Node) -> Option<String> {
        todo!()
    }

    /// OriginalAttr returns the decoded value attribute qname of element n
    /// had in the input, and false when n is not an element of the input or
    /// its input start tag had no such attribute.
    pub fn original_attr(&self, n: Node, qname: &str) -> Option<String> {
        todo!()
    }

    /// RestoreAttr puts attribute qname of element n back as the input wrote
    /// it (tree.Node.RestoreAttr), removing it when the input had none: the
    /// write a format makes when the value asked for reads as the input's.
    /// n must be one of the handle's branch elements or inside its own
    /// content, and an element of the input (ErrNotInput otherwise).
    pub fn restore_attr(&self, n: impl Into<Option<Node>>, qname: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Restore puts the input's bytes back for element n of the handle's own
    /// content (Original): when n is unchanged input it returns n; otherwise
    /// it replaces n (ReplaceWith) with a copy parsed from those bytes, which
    /// is written byte for byte as the input's, records the copy as made from
    /// the input element, and returns it. It fails with ErrNotInput when n
    /// has no original.
    pub fn restore(&self, n: impl Into<Option<Node>>) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }
}
