use crate::*;
use ooxml_tree::Node;

impl Env {
    /// syncAdoption keeps a tail deletion's adoption true after the paragraph
    /// properties of p, a paragraph of part, changed: when the author's
    /// deletion of the paragraphs after p took p's mark (revise.AdoptedBy),
    /// accepting it leaves p's content under the properties the deleted tail
    /// adopted, so the tail adopts p's again. Otherwise it does nothing.
    pub(crate) fn sync_adoption(
        &self,
        part: &str,
        p: Node,
    ) -> std::result::Result<(), gostd::Error> {
        let Some(tail) = self.reviser().adopted_by(p) else {
            return Ok(());
        };
        let h =
            self.work()
                .core()
                .range(part, "the deleted paragraphs after the target", p, tail)?;
        self.reviser().adopt_properties(&h, tail, p).map(drop)
    }
}
