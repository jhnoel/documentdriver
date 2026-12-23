use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;

// Insertion order after one anchor. Blocks a plan inserts after the same
// anchor keep the plan's order (docxdriver's insert_after_in_order): the
// second goes after the first, not between the anchor and the first.

impl Registry {
    /// InsertAfter returns the element a new block inserted after anchor goes
    /// after: anchor itself, or the last block an earlier insertion after it
    /// (or after one of those) placed, as long as each is still anchor's
    /// sibling.
    pub fn insert_after(&self, anchor: Node) -> Node {
        let mut target = anchor;
        let mut seen = HashSet::new();
        loop {
            let next = self.after.borrow().get(&target).copied();
            match next {
                Some(next)
                    if !seen.contains(&next)
                        && next.parent().is_some()
                        && next.parent() == anchor.parent() =>
                {
                    seen.insert(next);
                    target = next;
                }
                _ => return target,
            }
        }
    }

    /// NoteInsertedAfter records that block n was inserted after anchor.
    pub fn note_inserted_after(&self, anchor: Node, n: Node) {
        self.after.borrow_mut().insert(anchor, n);
    }
}
