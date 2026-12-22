use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// existingCommentParts checks, before any change, that every comment
    /// part the document has can be read (unreadable_target otherwise).
    pub(crate) fn existing_comment_parts(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// comment resolves a comment address to its record.
    pub(crate) fn comment(&self, at: &CommentAddress) -> std::result::Result<docx_edit::Comment, gostd::Error> {
        todo!()
    }
}

/// anchor is one element of a comment's anchor in a story: a range
/// marker (w:commentRangeStart or w:commentRangeEnd) or the run holding
/// its w:commentReference.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct Anchor {
    pub(crate) part: String,
    pub(crate) n: Node,
}

impl Env {
    /// anchors returns the anchors of the comments whose ids are listed, in
    /// every story part (the main document, headers, footers, notes),
    /// document order within each.
    pub(crate) fn anchors(&self, ids: &std::collections::BTreeMap<String, bool>) -> std::result::Result<Vec<Anchor>, gostd::Error> {
        todo!()
    }

    /// editor returns a handle that may change the content of the unit
    /// holding n (its nearest enclosing paragraph, cell, body or part root).
    pub(crate) fn editor(&self, part: &str, n: Node) -> Rc<ooxml_edit::Handle> {
        todo!()
    }
}
