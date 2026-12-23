use crate::*;
use ooxml_tree::Node;

impl Env {
    /// inInput reports whether element n of part was parsed from the part's
    /// input bytes: false for one this plan made (placed new, parsed from a
    /// fragment or copied).
    pub(crate) fn in_input(&self, part: &str, n: Node) -> std::result::Result<bool, gostd::Error> {
        Ok(n.span_in(self.work().tree(part)?).is_some())
    }

    /// drop_emptied removes element n, through h, when the operation left it
    /// with neither attributes nor content: the w:pPr that held a section
    /// break alone, so that making a break and removing it leaves the
    /// document as it was.
    pub(crate) fn drop_emptied(
        &self,
        h: &ooxml_edit::Handle,
        n: impl Into<Option<Node>>,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(n) = n.into() else {
            return Ok(());
        };
        if n.has_attrs() || n.first_child().is_some() {
            return Ok(());
        }
        h.remove_node(n)
    }
}
