use crate::*;
use gostd::Result;
use ooxml_tree::{NSStack, Node, Visitor};
use std::collections::HashSet;

/// The namespaces of the attributes that name a relationship (r:id,
/// r:embed and the like), Transitional and Strict.
pub(crate) const NS_REL: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
pub(crate) const NS_REL_STRICT: &str = "http://purl.oclc.org/ooxml/officeDocument/relationships";

/// relNames is a Visitor that collects the ids of the form rIdN the
/// attributes of the relationships namespaces name.
#[derive(Default)]
struct RelNames {
    ns: NSStack,
    ids: HashSet<String>,
}

impl Visitor for RelNames {
    /// Start records the ids element n names.
    fn start(&mut self, n: Node) -> Result<()> {
        self.ns.push(n);
        for (name, value) in n.attrs_seq() {
            let Some((prefix, _)) = name.split_once(':') else {
                continue;
            };
            if value.starts_with("rId")
                && !self.ids.contains(&*value)
                && matches!(self.ns.lookup(prefix), Some(NS_REL | NS_REL_STRICT))
            {
                self.ids.insert(value.into_owned());
            }
        }
        Ok(())
    }

    /// End leaves element n's scope.
    fn end(&mut self, _: Node) -> Result<()> {
        self.ns.pop();
        Ok(())
    }

    /// Leaf passes over a node that names no relationship.
    fn leaf(&mut self, _: Node) -> Result<()> {
        Ok(())
    }
}

impl Rels {
    /// dangling returns the ids of the form rIdN that the source part names in
    /// its content and its relationships do not have, leaving out those Remove
    /// took out; none for a part that cannot be read. The part is scanned, not
    /// parsed into a tree, so a large one costs little memory.
    pub(crate) fn dangling(&self) -> HashSet<String> {
        self.named_ids().unwrap_or_default()
    }

    /// named_ids is dangling, or the error of a part that cannot be read.
    fn named_ids(&self) -> Result<HashSet<String>> {
        let mut v = RelNames::default();
        if self.source == "/" || !self.pkg.has(&self.source) || !self.pkg.is_xml(&self.source) {
            return Ok(v.ids);
        }
        let part = self.pkg.part(&self.source)?;
        let content = part.m.current()?;
        let text: &[u8] = &content;
        if gostd::strings::bytes::contains(text, b"rId") {
            match content {
                Content::Text(original) => ooxml_tree::scan_string(original, &mut v)?,
                _ => ooxml_tree::scan(text, &mut v)?,
            }
            for rel in self.all() {
                v.ids.remove(&rel.id);
            }
            for id in self.removed.borrow().iter() {
                v.ids.remove(id);
            }
        }
        Ok(v.ids)
    }
}
