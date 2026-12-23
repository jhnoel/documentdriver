use crate::*;
use ooxml_tree::Node;

// Implied elements. An operation that needs a setting to do its own
// work turns it on as a side effect (header.set kind first makes the
// section's w:titlePg). The element it made for that is marked implied,
// so that the operation undoing the work (header.delete of that story)
// can take it away again when nothing else needs it, and a plan that
// makes the story and deletes it changes nothing. An operation that
// sets the element itself (section.set_first_page) clears the mark: it
// is then asked for, not implied.

impl Workspace {
    /// MarkImplied marks element n as made by an operation as a side effect.
    pub fn mark_implied(&self, n: Node) {
        self.implied.borrow_mut().insert(n);
    }

    /// Implied reports whether element n is marked implied (MarkImplied) and
    /// was not set explicitly since.
    pub fn implied(&self, n: Node) -> bool {
        self.implied.borrow().contains(&n)
    }

    /// ClearImplied removes n's implied mark: an operation set it explicitly.
    pub fn clear_implied(&self, n: Node) {
        self.implied.borrow_mut().remove(&n);
    }
}
