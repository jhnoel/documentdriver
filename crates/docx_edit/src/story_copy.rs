use crate::*;
use docx_model::{attr_or, is_w, para_id_value};
use gostd::path;
use ooxml_tree::Node;
use std::collections::{BTreeMap, HashSet};

/// StoryCopyLimit bounds what the story parts one plan copies (CopyStory)
/// take, as storyCost counts it. Each copy is a parsed part of its own until the plan is
/// done, and the sections that share a part can be many: without a bound a
/// small document and a short plan need any amount of memory.
pub const STORY_COPY_LIMIT: usize = 64 << 20;

/// storyCost is what a copy of the story part data counts against
/// StoryCopyLimit: its bytes, and 256 for each tag, because a part of many
/// small elements takes far more memory parsed than its bytes say.
fn story_cost(data: &[u8]) -> usize {
    data.len() + 256 * data.iter().filter(|&&b| b == b'<').count()
}

gostd::sentinel! {
    /// ErrStoryCopyLimit is CopyStory's error for a copy past StoryCopyLimit;
    /// nothing is copied.
    pub fn err_story_copy_limit = "edit: the plan's copies of shared headers and footers pass the limit"
}

/// StoryCopy is a header or footer part CopyStory copied: the copy, and
/// the identities it holds in common with the part it was copied from
/// until Renew.
#[derive(Clone, Debug, Default)]
pub struct StoryCopy {
    /// the copy
    pub part: String,
    paras: HashSet<String>,
    revisions: HashSet<String>,
    bookmarks: HashSet<String>,
}

impl Workspace {
    /// CopyStory gives reference ref (a w:headerReference or
    /// w:footerReference, changed through h) a part of its own: a copy of
    /// story part part, beside it, named after stem (header, footer), of
    /// relationship type rel and content type ct, with the bytes part has
    /// now and the same relationships under the same ids. The parts those
    /// name (a picture) stay shared. The copy keeps the paragraph ids,
    /// revision ids and bookmarks of part, so that what read shows of part
    /// can still be edited in it; Renew parts them. A copy that would take
    /// the plan's copies past StoryCopyLimit is ErrStoryCopyLimit.
    pub fn copy_story(
        &self,
        h: &ooxml_edit::Handle,
        ref_: Node,
        part: &str,
        stem: &str,
        rel: &str,
        ct: &str,
    ) -> gostd::Result<StoryCopy> {
        let doc = self.tree(part)?;
        let data = doc.bytes();
        let cost = story_cost(data.as_ref());
        if cost > STORY_COPY_LIMIT - self.copied.get() {
            return Err(err_story_copy_limit());
        }
        self.copied.set(self.copied.get() + cost);
        let name = opc::rels_name(part);
        let related = match self.pkg.has(&name) {
            true => Some(self.pkg.part(&name)?.bytes()?),
            false => None,
        };
        let mut c = StoryCopy {
            part: self.part_name(&path::dir(part), stem, ".xml"),
            ..Default::default()
        };
        let rid = self.add_part_from(&self.doc, rel, ct, &c.part, &data)?;
        if let Some(related) = related {
            let name = opc::rels_name(&c.part);
            self.core.declare_part(&name);
            self.pkg
                .add_part(&name, &related, ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS)?;
        }
        let own = self.tree(&c.part)?;
        if let (Some(root), Some(src)) = (own.root(), doc.root()) {
            self.core.record_copy(root, src);
        }
        own.node().walk(&mut |n| {
            if is_w(n, "p") {
                c.paras.insert(stored_para_id(n));
            } else if is_revision(n, true) {
                c.revisions.insert(attr_or(n, "id").to_string());
            } else if is_w(n, "bookmarkStart") {
                c.bookmarks.insert(attr_or(n, "id").to_string());
            }
            true
        });
        h.set_node_attr(ref_, id_attr(ref_), &rid)?;
        Ok(c)
    }

    /// Renew makes what the copy still has of the original's identities its
    /// own, once the operation (its index op) has edited it: each paragraph
    /// id and revision id it shares gets a fresh one, the same for every
    /// element that held it (the two halves of a range, the two forms of
    /// alternate content), and a bookmark it shares goes, as a bookmark's
    /// name is one place in the document: the original's.
    pub fn renew(&self, c: &StoryCopy, op: i64) -> gostd::Result<()> {
        let doc = self.tree(&c.part)?;
        let h = self.core.part(&c.part)?;
        let (mut paras, mut revisions, mut bookmarks) = (vec![], vec![], vec![]);
        // the shared paragraph ids left, in document order
        let (mut old, mut seen) = (Vec::new(), HashSet::new());
        doc.node().walk(&mut |n| {
            if is_w(n, "p") {
                let id = stored_para_id(n);
                if para_id_value(&id).is_some() && c.paras.contains(&id) {
                    if seen.insert(id.clone()) {
                        old.push(id.clone());
                    }
                    paras.push((n, id));
                }
            } else if is_revision(n, true) {
                let id = attr_or(n, "id").to_string();
                if !id_attr(n).is_empty() && c.revisions.contains(&id) {
                    revisions.push((n, id));
                }
            } else if (is_w(n, "bookmarkStart") || is_w(n, "bookmarkEnd"))
                && c.bookmarks.contains(&*attr_or(n, "id"))
            {
                bookmarks.push(n);
            }
            true
        });
        if !old.is_empty() {
            let fresh = self.para_ids(&c.part, op, 0, old.len() as i64)?;
            let ids: BTreeMap<_, _> = old.into_iter().zip(fresh).collect();
            for (p, id) in paras {
                h.set_node_attr(p, para_id_attr(p), &ids[&id])?;
            }
        }
        let mut ids = BTreeMap::new();
        for (n, id) in revisions {
            if !ids.contains_key(&id) {
                ids.insert(id.clone(), self.revision_id(&c.part)?);
            }
            h.set_node_attr(n, id_attr(n), &ids[&id])?;
        }
        for n in bookmarks {
            h.remove_node(n)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A copy costs its bytes and 256 for each tag.
    #[test]
    fn story_costs() {
        for (data, want) in [
            (String::new(), 0),
            ("text".into(), 4),
            ("<w:p/>".into(), 6 + 256),
            ("<w:p></w:p>".repeat(9), 9 * (11 + 512)),
        ] {
            assert_eq!(story_cost(data.as_bytes()), want, "{data}");
        }
    }
}
