use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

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
    pub fn delete_units(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        units: &[Node],
    ) -> std::result::Result<(), gostd::Error> {
        let mut group = Vec::new();
        for &u in units {
            if u.parent().is_some() {
                self.delete_unit(h, u, &mut group)?;
            }
        }
        self.delete_group(h, &mut group)
    }

    /// delete_group deletes the runs gathered in group, which it empties.
    fn delete_group(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        group: &mut Vec<Node>,
    ) -> std::result::Result<(), gostd::Error> {
        if group.is_empty() {
            return Ok(());
        }
        self.delete(h, &std::mem::take(group))
    }

    /// delete_unit adds n to group, or deletes the group and descends into n.
    fn delete_unit(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        n: Node,
        group: &mut Vec<Node>,
    ) -> std::result::Result<(), gostd::Error> {
        if deletable(n) {
            if group.last().is_some_and(|&last| !adjacent(last, n)) {
                self.delete_group(h, group)?;
            }
            group.push(n);
            return Ok(());
        }
        // A marker or anything else between deleted runs stays outside
        // the deletion, as docxdriver leaves it.
        self.delete_group(h, group)?;
        if !docx_model::is_rev_del(n) && is_descended(n) {
            for c in n.elements() {
                self.delete_unit(h, c, group)?;
            }
            self.delete_group(h, group)?;
        }
        Ok(())
    }
}

/// adjacent reports whether b is a's next element sibling.
pub(crate) fn adjacent(a: Node, b: Node) -> bool {
    a.parent() == b.parent() && docx_model::next_element(a) == Some(b)
}

impl Reviser {
    /// OwnInsertion returns the author's own pending insertion (w:ins or
    /// w:moveTo) at or above n, below the paragraph, or nil.
    pub fn own_insertion(&self, n: Node) -> Option<Node> {
        self.own_insertion_(n, None)
    }

    /// InsertPlaced records the insertion of nodes, consecutive siblings just
    /// placed in a paragraph (new runs), and returns the w:ins that holds
    /// them. Content placed inside the author's own pending insertion is
    /// already part of it (Word edits its own pending text in place): nothing
    /// is recorded. Otherwise, unless join is false, new content beside the
    /// author's own pending insertion extends it (docxdriver's merge_own_ins:
    /// the left neighbour first), and anything else is wrapped in a new w:ins.
    pub fn insert_placed(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        nodes: &[Node],
        join: bool,
    ) -> std::result::Result<Node, gostd::Error> {
        contiguous(nodes)?;
        if let Some(own) = nodes[0].parent().and_then(|p| self.own_insertion_(p, None)) {
            return Ok(own);
        }
        if join {
            if let Some(left) = docx_model::prev_element(nodes[0]).filter(|&n| self.own_wrapper(n))
            {
                for &n in nodes {
                    h.append(left, n).map_err(revise_failed)?;
                }
                return Ok(left);
            }
            if let Some(right) =
                docx_model::next_element(nodes[nodes.len() - 1]).filter(|&n| self.own_wrapper(n))
            {
                for &n in nodes.iter().rev() {
                    h.prepend(right, n).map_err(revise_failed)?;
                }
                return Ok(right);
            }
        }
        self.insert(h, nodes)
    }

    /// ownWrapper reports whether n is a w:ins the author wrote.
    pub(crate) fn own_wrapper(&self, n: Node) -> bool {
        docx_model::is_w(n, "ins") && docx_model::attr_or(n, "author") == self.author
    }
}
