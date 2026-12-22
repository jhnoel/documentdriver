use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Reviser {
    /// DeleteUnits records the deletion of units, the maximal elements of an
    /// isolated span (span.Isolated.Units) in document order, which may have
    /// different parents (delete_tracked_range): runs and paragraph-level
    /// equations go into w:del wrappers (Delete), consecutive siblings sharing
    /// one; wrappers a deletion cannot hold (hyperlinks, fields, smart tags,
    /// custom XML, bidi wrappers, insertions) have their content deleted
    /// inside them, so another author's insertion gets a nested w:del; content
    /// already deleted stays as it is, and the author's own pending insertion
    /// is removed outright. Range markers, properties and content the engine
    /// does not know keep their place.
    pub fn delete_units(&self, h: &Rc<ooxml_edit::Handle>, units: &[Node]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// adjacent reports whether b is a's next element sibling.
pub(crate) fn adjacent(a: Node, b: Node) -> bool {
    todo!()
}

impl Reviser {
    /// OwnInsertion returns the author's own pending insertion (w:ins or
    /// w:moveTo) at or above n, below the paragraph, or nil.
    pub fn own_insertion(&self, n: Node) -> Option<Node> {
        todo!()
    }

    /// InsertPlaced records the insertion of nodes, consecutive siblings just
    /// placed in a paragraph (new runs), and returns the w:ins that holds
    /// them. Content placed inside the author's own pending insertion is
    /// already part of it (Word edits its own pending text in place): nothing
    /// is recorded. Otherwise, unless join is false, new content beside the
    /// author's own pending insertion extends it (docxdriver's merge_own_ins:
    /// the left neighbour first), and anything else is wrapped in a new w:ins.
    pub fn insert_placed(&self, h: &Rc<ooxml_edit::Handle>, nodes: &[Node], join: bool) -> std::result::Result<Node, gostd::Error> {
        todo!()
    }

    /// ownWrapper reports whether n is a w:ins the author wrote.
    pub(crate) fn own_wrapper(&self, n: impl Into<Option<Node>>) -> bool {
        todo!()
    }
}
