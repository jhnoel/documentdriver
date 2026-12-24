use crate::*;
use docx_model::{StoryKind, is_w};
use ooxml_ctypes::{REL_COMMENTS, REL_ENDNOTES, REL_FOOTER, REL_FOOTNOTES, REL_HEADER};
use ooxml_tree::Node;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

// Paragraph identity. docxdriver resolves w14:paraIds when a paragraph is
// first addressed and again when it writes the package, each time over
// the document as it then stands: a paragraph without a valid id gets one
// seeded by its story position at that moment. An operation that inserts
// or removes paragraphs before it (a table operation, insert_paragraph)
// shifts that position, so the id the plan addressed is not the id
// written. Here the ids are resolved once, when the workspace opens, over
// the input document, and bound to the paragraph nodes: the id a plan
// reads is the id it writes, whatever runs first (listed as a known
// difference).

impl Workspace {
    /// resolveParaIDs resolves the paragraph ids of the main document part and
    /// of the other stories, as read shows them.
    pub(crate) fn resolve_para_ids(&self) -> gostd::Result<()> {
        let x = docx_model::XML {
            doc: self.tree(&self.doc)?,
        };
        let part = self.doc.strip_prefix('/').unwrap_or(&self.doc);
        let idx = Rc::unwrap_or_clone(x.resolve_paragraph_ids(part, self.opt.source));
        if let Some(err) = idx.allocation_err {
            return Err(err);
        }
        self.ids.replace(Rc::unwrap_or_clone(idx.ids));
        self.repaired.replace(idx.repaired);
        self.resolve_story_ids(&x);
        Ok(())
    }

    /// resolve_story_ids resolves the paragraph ids of the stories of main
    /// document x outside it. A part that cannot be read has none, as read
    /// leaves it out.
    fn resolve_story_ids(&self, x: &docx_model::XML) {
        let mut parts = Vec::new();
        for (rel, kind) in [
            (REL_HEADER, StoryKind::Chrome),
            (REL_FOOTER, StoryKind::Chrome),
            (REL_FOOTNOTES, StoryKind::Notes),
            (REL_ENDNOTES, StoryKind::Notes),
            (REL_COMMENTS, StoryKind::Comments),
        ] {
            for name in self.related_parts(rel).unwrap_or_default() {
                if name != self.doc && !parts.iter().any(|(n, _)| *n == name) {
                    parts.push((name, kind));
                }
            }
        }
        if let Ok(rels) = self.pkg.rels(&self.doc) {
            let targets: HashMap<String, String> = rels
                .all()
                .into_iter()
                .filter_map(|r| Some((r.id.to_string(), rels.target_part(&r).ok()?)))
                .collect();
            docx_model::order_stories(x, &mut parts, &|id| targets.get(id).cloned());
        }
        let read: Vec<docx_model::StoryPart<'_>> = parts
            .iter()
            .filter_map(|(name, kind)| {
                Some(docx_model::StoryPart {
                    name,
                    root: self.tree(name).ok()?.root()?,
                    kind: *kind,
                })
            })
            .collect();
        let found = docx_model::resolve_story_ids(&read, &self.ids.borrow(), self.opt.source);
        let (mut ids, mut repaired) = (self.ids.borrow_mut(), self.repaired.borrow_mut());
        let mut places = self.stories.borrow_mut();
        for p in found {
            places.insert(p.id.clone(), (read[p.part].name.to_string(), p.node));
            ids.insert(p.node, docx_model::ParaID { id: p.id, ord: -1 });
            repaired.insert(p.node, p.repaired);
        }
    }

    /// ParaID returns the identity of paragraph p of any story as resolved
    /// when the workspace opened (its valid w14:paraId, or the repair it will
    /// be written with), and None for a paragraph that did not exist then.
    pub fn para_id(&self, p: Node) -> Option<docx_model::ParaID> {
        self.ids.borrow().get(&p).cloned()
    }

    /// story_address is the address of paragraph p of any story: the one it
    /// had when the workspace opened, or the id stored on a paragraph made
    /// since, "" where that has none.
    pub fn story_address(&self, p: Node) -> String {
        self.para_id(p)
            .map_or_else(|| stored_para_id(p), |id| id.id)
    }

    /// story_paragraph finds the paragraph of a story outside the main
    /// document part with address at (upper case): its part and node, None
    /// where there is none or an earlier operation removed it.
    pub fn story_paragraph(&self, at: &str) -> Option<(String, Node)> {
        if let Some((part, p)) = self.stories.borrow().get(at).cloned() {
            let there = self.pkg.has(&part) && self.tree(&part).is_ok_and(|d| in_tree(&d, p));
            return there.then_some((part, p));
        }
        // One made since the workspace opened.
        self.story_parts()
            .ok()?
            .into_iter()
            .filter(|name| *name != self.doc)
            .find_map(|name| {
                let mut found = None;
                self.tree(&name).ok()?.node().walk(&mut |n| {
                    if is_w(n, "p") && self.para_id(n).is_none() && stored_para_id(n) == at {
                        found = Some(n);
                    }
                    found.is_none()
                });
                Some((name, found?))
            })
    }
}

/// paraIDAttr returns the qualified name of p's stored paraId attribute
/// (whatever its prefix, as the read model finds it), or "".
pub(crate) fn para_id_attr(p: Node) -> &'static str {
    p.attr_names_seq()
        .find(|&name| match name.split_once(':') {
            Some((prefix, local)) => local == "paraId" && prefix != "xmlns",
            None => name == "paraId",
        })
        .unwrap_or("")
}

impl Workspace {
    /// Finish prepares the working copy for commit. Unless the save is a no-op
    /// (no part changed), it writes every paragraph id that is missing (a
    /// paragraph with no paraId attribute at all), in the main document part
    /// and in its headers, footers and notes, as resolved at open, through the write-set kinds for repaired identity
    /// attributes and root namespaces, untargeted paragraphs included: left
    /// unstored, those ids would be re-derived from the changed file's bytes
    /// on the next read and every address an agent holds would break. It is
    /// the one stated exception to leaving untargeted content alone. Stored
    /// ids that are malformed or duplicated are never rewritten (duplicates
    /// are addressed by position). Finish also gives every paragraph the plan
    /// created without a unique valid id of its own (a copy) a fresh one. Call
    /// it once, after the last operation and before Verify and commit.
    pub fn finish(&self) -> gostd::Result<()> {
        if self.pkg.changed_parts()?.is_empty() {
            return Ok(());
        }
        let doc = self.tree(&self.doc)?;
        let all = (docx_model::XML { doc }).all_paragraphs();
        let repaired = self.repaired.borrow().clone();
        let missing: Vec<Node> = all
            .iter()
            .copied()
            .filter(|p| repaired.get(p).copied().unwrap_or(false) && para_id_attr(*p).is_empty())
            .collect();
        if !missing.is_empty() {
            let w14 = w14();
            self.core
                .ensure_root_namespace(&self.doc, w14.prefix, w14.uris[0], true)?;
            let qname = format!("{}:paraId", w14.prefix);
            for p in missing {
                let id = self.para_id(p).unwrap_or_default().id;
                self.core.repair(&self.doc, p, &qname, &id).map_err(
                    |err| gostd::errorf!(wrap err; "edit: writing the paragraph id {id}: {err}"),
                )?;
            }
        }
        self.fix_created_para_ids(&all)?;
        // A main document whose relationships cannot be read has no other
        // story, as at open.
        for part in self.story_parts().unwrap_or_default() {
            if part != self.doc {
                self.store_story_ids(&part)?;
            }
        }
        Ok(())
    }

    /// store_story_ids writes the ids the paragraphs of part, a story outside
    /// the main document part, lack: those resolved at open, and fresh ones
    /// for the paragraphs the plan made. The stored copies of text boxes,
    /// separator notes and the comments' paragraphs have none. A part that cannot be read, or
    /// whose root gives the prefix another meaning, stays as it is.
    fn store_story_ids(&self, part: &str) -> gostd::Result<()> {
        if self.related_parts(REL_COMMENTS)?.iter().any(|c| c == part) {
            return Ok(());
        }
        let Some(root) = self.tree(part).ok().and_then(|doc| doc.root()) else {
            return Ok(());
        };
        let missing = without_id(root);
        let w14 = w14();
        if missing.is_empty()
            || self
                .core
                .ensure_root_namespace(part, w14.prefix, w14.uris[0], true)
                .is_err()
        {
            return Ok(());
        }
        let qname = format!("{}:paraId", w14.prefix);
        let (known, made): (Vec<Node>, Vec<Node>) = missing
            .into_iter()
            .partition(|&p| self.para_id(p).is_some());
        for p in known {
            let id = self.story_address(p);
            self.core.repair(part, p, &qname, &id)?;
        }
        if made.is_empty() {
            return Ok(());
        }
        let mut free = self.para_id_allocator(part)?;
        for (k, p) in made.into_iter().enumerate() {
            let k = (k as u64).to_le_bytes();
            let seed = [&self.opt.source[..], b"|created|", part.as_bytes(), &k].concat();
            let id = docx_model::format_para_id(free.allocate(&seed)?);
            match self.core.created(p) {
                true => self.core.set_created_attr(p, &qname, &id)?,
                false => self.core.repair(part, p, &qname, &id)?,
            }
        }
        Ok(())
    }
}

/// without_id returns the paragraphs under root that store no paraId,
/// except those of the stored copies of text boxes and of separator notes.
fn without_id(root: Node) -> Vec<Node> {
    let boxes = docx_model::find_text_boxes(root);
    let (mut out, mut copied) = (Vec::new(), HashSet::new());
    root.walk(&mut |n| {
        if docx_model::is_separator_note(n) {
            return false;
        }
        if boxes.is_copy(n) || n.parent().is_some_and(|p| copied.contains(&p)) {
            copied.insert(n);
        } else if is_w(n, "p") && para_id_attr(n).is_empty() {
            out.push(n);
        }
        true
    });
    out
}
