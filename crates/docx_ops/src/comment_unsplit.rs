use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// inputUnchanged reports whether paragraph p is an element of part as
    /// the plan opened it that no operation has changed yet: the only kind
    /// of paragraph whose input bytes a later restore can put back.
    pub(crate) fn input_unchanged(&self, part: &str, p: Node) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// unsplit puts back the input's runs of the paragraph an earlier
    /// comment.add of the plan split for comment id (rulings R2: a comment
    /// added and deleted again writes nothing). It acts only when the
    /// paragraph, its markers gone, is exactly as the split left it, so that
    /// the split is the only change in it: each child the split made goes,
    /// and each input child it changed is restored to the input's bytes
    /// (core.Handle.Restore). A paragraph changed since, or a child holding a
    /// paragraph or table (a text box, whose paragraphs other operations
    /// address by node), is left as it is.
    pub(crate) fn unsplit(&self, id: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// attachedTo reports whether n is in doc's tree.
pub(crate) fn attached_to(doc: Document, n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// holdsBlock reports whether element n holds a paragraph or a table.
pub(crate) fn holds_block(n: Node) -> bool {
    todo!()
}
