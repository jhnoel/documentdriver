use crate::*;
use ooxml_tree::Node;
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
    /// resolveParaIDs resolves the main document part's paragraph ids.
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
        Ok(())
    }

    /// ParaID returns the identity of paragraph p of the main document part as
    /// resolved when the workspace opened (its valid w14:paraId, or the repair
    /// it will be written with), and false for a paragraph that did not exist
    /// then.
    pub fn para_id(&self, p: Node) -> Option<docx_model::ParaID> {
        self.ids.borrow().get(&p).cloned()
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
    /// (no part changed), it writes every paragraph id that is missing from
    /// the main document part (a paragraph with no paraId attribute at all),
    /// as resolved at open, through the write-set kinds for repaired identity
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
        self.fix_created_para_ids(&all)
    }
}
