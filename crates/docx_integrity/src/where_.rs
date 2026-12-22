use crate::*;

impl Findings {
    /// Where returns where an occurrence's element is, for a reader of the
    /// part's bytes: the element's name as the part writes it (w:ins) and the
    /// byte offset in the part where its start tag begins. node is an index
    /// from Instance.Nodes. ok is false when the part was not kept, has no
    /// such element, or was parsed rewritten (transcoded, or a fault
    /// corrected), so that offsets in it are not offsets in the part.
    pub fn where_(&self, part: &str, node: i64) -> Option<(String, i64)> {
        let d = self.docs.borrow().get(part).cloned()?;
        let offset = d
            .element_starts()?
            .get(usize::try_from(node).ok()?)
            .copied()?;
        let e = d.at(node)?;
        let name = if e.prefix.is_empty() {
            e.local.clone()
        } else {
            format!("{}:{}", e.prefix, e.local)
        };
        Some((name, offset))
    }
}
