use crate::*;
use ooxml_tree::Node;

impl Env {
    /// inInput reports whether element n of part was parsed from the part's
    /// input bytes: false for one this plan made (placed new, parsed from a
    /// fragment or copied).
    pub(crate) fn in_input(&self, part: &str, n: Node) -> std::result::Result<bool, gostd::Error> {
        Ok(n.span_in(self.work().tree(part)?).is_some())
    }

    /// dropMadeEmpty removes element n of part, through h, when this plan
    /// made it and it is left with neither attributes nor content (the
    /// w:pPr made to hold a section break that was removed again), so that
    /// making something and removing it leaves the document as it was. An
    /// element the input had stays, empty or not.
    pub(crate) fn drop_made_empty(
        &self,
        part: &str,
        h: &ooxml_edit::Handle,
        n: impl Into<Option<Node>>,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(n) = n.into() else {
            return Ok(());
        };
        if n.has_attrs() || n.first_child().is_some() || self.in_input(part, n)? {
            return Ok(());
        }
        h.remove_node(n)
    }
}
