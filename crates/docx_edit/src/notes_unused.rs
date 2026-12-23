use crate::*;
use docx_model::{attr, attr_or, is_w};
use ooxml_ctypes::{REL_COMMENTS, REL_ENDNOTES, REL_FOOTER, REL_FOOTNOTES, REL_HEADER};
use ooxml_tree::{Kind, Node};
use std::collections::HashSet;

// Notes no reference names any more.
//
// A footnote or endnote is its reference's: deleting the reference
// deletes the note, as Word does (docs/contract.md §4). Operations
// delete references with the content that holds them (a paragraph, a
// row, a table, a placeholder a replacement leaves out, a revision
// settled), so the notes are removed once, after the last operation:
// each note that no reference names now and that a reference named
// before the plan, or that this plan made, goes. A tracked deletion
// keeps its reference in the document, inside w:del, so the note stays
// until the deletion is accepted. The input's own unreferenced notes
// (§10) and its separator notes stay.

/// noteKind names one kind of note: its notes part's relationship type,
/// its element and its reference element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NoteKind {
    pub(crate) rel: &'static str,
    pub(crate) note: &'static str,
    pub(crate) ref_: &'static str,
}

/// noteKinds are footnotes and endnotes.
pub(crate) static NOTE_KINDS: [NoteKind; 2] = [
    NoteKind {
        rel: REL_FOOTNOTES,
        note: "footnote",
        ref_: "footnoteReference",
    },
    NoteKind {
        rel: REL_ENDNOTES,
        note: "endnote",
        ref_: "endnoteReference",
    },
];

/// noteRefs are the note ids references name, one set per kind (the
/// index of noteKinds).
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct NoteRefs(pub(crate) [HashSet<String>; 2]);

impl NoteRefs {
    /// add records reference element n, when it is one, by its kind and id.
    pub(crate) fn add(&mut self, n: Node, space: &str) {
        if !space.is_empty() && !wml().uris.contains(&space) {
            return;
        }
        for (refs, k) in self.0.iter_mut().zip(&NOTE_KINDS) {
            if n.local() == k.ref_ {
                refs.insert(attr_or(n, "id").into_owned());
            }
        }
    }
}

/// refsVisitor is a tree.Visitor that collects the note references of a
/// scanned part.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct RefsVisitor {
    pub(crate) ns: ooxml_tree::NSStack,
    pub(crate) refs: NoteRefs,
}

impl ooxml_tree::Visitor for RefsVisitor {
    /// End closes n's namespace scope.
    fn end(&mut self, _: Node) -> gostd::Result<()> {
        self.ns.pop();
        Ok(())
    }
    /// Leaf ignores text and the other leaves.
    fn leaf(&mut self, _: Node) -> gostd::Result<()> {
        Ok(())
    }
    /// Start records n when it is a note reference.
    fn start(&mut self, n: Node) -> gostd::Result<()> {
        self.ns.push(n);
        self.refs.add(n, self.ns.space(n));
        Ok(())
    }
}

impl Workspace {
    /// treeRefs adds the note references in part's working tree to refs.
    pub(crate) fn tree_refs(&self, part: &str, refs: &mut NoteRefs) -> gostd::Result<()> {
        self.tree(part)?.node().walk(&mut |n| {
            if n.kind() == Kind::ElementNode {
                refs.add(n, n.space());
            }
            n.kind() == Kind::ElementNode || n.kind() == Kind::DocumentNode
        });
        Ok(())
    }
}

/// isSeparator reports whether note element n is one of the notes Word
/// keeps in every notes part (a separator, a continuation separator or
/// a continuation notice), which no reference names.
pub(crate) fn is_separator(n: Node) -> bool {
    attr(n, "type").is_some_and(|t| t != "normal")
}

/// commentRefs returns the ids the w:commentReference elements in n name,
/// in document order.
fn comment_refs(n: Node) -> Vec<String> {
    let mut ids = Vec::new();
    n.walk(&mut |e| {
        if is_w(e, "commentReference") {
            ids.push(attr_or(e, "id").into_owned());
        }
        true
    });
    ids
}

/// noteCandidate is a note no reference names now.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct NoteCandidate {
    pub(crate) part: String,
    pub(crate) kind: usize,
    pub(crate) n: Node,
    pub(crate) made: bool,
}

impl Workspace {
    /// DropUnreferencedNotes removes each footnote and endnote of the main
    /// document that no reference names any more and that a reference of
    /// the input's main document named, or that this plan made. Run after
    /// the last operation, before DropUnused (which then removes a notes
    /// part this plan made and left with its separators only). The comments
    /// anchored in a removed note go with it (dropNoteComments). It does
    /// nothing when the main document was not changed. It declares what it
    /// changes.
    pub fn drop_unreferenced_notes(&self) -> gostd::Result<()> {
        let d = self.core.declared();
        if !d.parts().contains(&plan::part_key(&self.doc))
            && d.targets(&self.doc).is_empty()
            && d.containers(&self.doc).is_empty()
        {
            return Ok(());
        }
        if let Err(err) = self.pkg.rels(&self.doc)
            && err.find::<opc::PartError>().is_some()
        {
            // The document's relationships cannot be read: which parts hold
            // its notes is not known, so every note stays, and the plan,
            // which read none either, added none.
            return Ok(());
        }
        let mut parts = [String::new(), String::new()];
        for (part, k) in parts.iter_mut().zip(&NOTE_KINDS) {
            *part = self.notes_part(k.rel)?.unwrap_or_default();
        }
        if parts.iter().all(String::is_empty) {
            return Ok(());
        }
        let mut now = NoteRefs::default();
        self.tree_refs(&self.doc, &mut now)?;
        let cands = self.unreferenced_notes(&parts, &now);
        if cands.is_empty() {
            return Ok(());
        }
        // A reference elsewhere (a header, a comment, a note) keeps its
        // note too, though Word writes them only in the main document.
        if let Err(err) = self.other_refs(&parts, &mut now) {
            if err.is(&err_unknown_refs()) {
                // A part that may hold references cannot be read: which
                // notes it keeps is not known, so every note stays.
                return Ok(());
            }
            return Err(err);
        }
        let mut before: Option<NoteRefs> = None;
        let mut comments = Vec::new();
        for c in cands {
            let id = &*attr_or(c.n, "id");
            if now.0[c.kind].contains(id) {
                continue;
            }
            if !c.made {
                let before = match &mut before {
                    Some(refs) => refs,
                    none => none.insert(self.input_refs()?),
                };
                if !before.0[c.kind].contains(id) {
                    continue; // the input's own orphan
                }
            }
            comments.extend(comment_refs(c.n));
            self.core.part(&c.part)?.remove_node(c.n)?;
        }
        self.drop_note_comments(&comments)
    }

    /// dropNoteComments removes the comments ids name, which stood in removed
    /// notes, each with its replies: a comment without a reference is not
    /// valid. One a story still references stays.
    fn drop_note_comments(&self, ids: &[String]) -> gostd::Result<()> {
        if ids.is_empty() {
            return Ok(());
        }
        let mut kept = HashSet::new();
        for part in self.story_parts()? {
            kept.extend(comment_refs(self.tree(&part)?.node()));
        }
        let by_id = self.comments_by_id()?;
        // An id without a record is a reference without a comment.
        let roots: Vec<Comment> = ids
            .iter()
            .filter(|&id| !kept.contains(id))
            .filter_map(|id| by_id.get(id).cloned())
            .collect();
        if roots.is_empty() {
            return Ok(());
        }
        let mut drop = self.comment_threads(&roots)?;
        drop.retain(|c| !kept.contains(&c.id));
        if drop.is_empty() {
            return Ok(());
        }
        self.remove_comments(&drop)
    }

    /// unreferencedNotes returns the notes of the notes parts (parts, by
    /// kind; "" for a kind the document has none of) whose id no reference
    /// of now names, separators left out.
    pub(crate) fn unreferenced_notes(
        &self,
        parts: &[String; 2],
        now: &NoteRefs,
    ) -> Vec<NoteCandidate> {
        let mut out = Vec::new();
        for (kind, part) in parts.iter().enumerate() {
            if part.is_empty() {
                continue;
            }
            // A notes part that cannot be read is the input's defect
            // (contract section 10): its notes are left as stored.
            let Ok(doc) = self.tree(part) else { continue };
            let Some(root) = doc.root() else { continue };
            for e in root.elements_seq() {
                if !is_w(e, NOTE_KINDS[kind].note)
                    || is_separator(e)
                    || now.0[kind].contains(&*attr_or(e, "id"))
                {
                    continue;
                }
                out.push(NoteCandidate {
                    part: part.clone(),
                    kind,
                    n: e,
                    made: e.span_in(doc).is_none(),
                });
            }
        }
        out
    }

    /// otherRefs adds to refs the note references of the main document's
    /// headers, footers, comments and notes parts (parts).
    pub(crate) fn other_refs(&self, parts: &[String; 2], refs: &mut NoteRefs) -> gostd::Result<()> {
        let mut names = Vec::new();
        for rel in [REL_HEADER, REL_FOOTER, REL_COMMENTS] {
            names.extend(self.related_parts(rel)?);
        }
        names.extend(parts.iter().filter(|p| !p.is_empty()).cloned());
        for name in names {
            self.tree_refs(&name, refs)
                .map_err(|_| err_unknown_refs())?;
        }
        Ok(())
    }

    /// inputRefs returns the note references of the main document as the
    /// input stored it, read from its original bytes without a tree.
    pub(crate) fn input_refs(&self) -> gostd::Result<NoteRefs> {
        let mut v = RefsVisitor::default();
        if let Some(src) = self.pkg.part(&self.doc)?.original_rc()? {
            ooxml_tree::scan(src.as_bytes(), &mut v)?;
        }
        Ok(v.refs)
    }
}

/// onlySeparators reports whether the root of a notes part holds no
/// element but separator notes: a part this plan made whose notes were
/// all removed again.
pub(crate) fn only_separators(root: Node) -> bool {
    root.elements_seq().all(is_separator)
}

impl Workspace {
    /// dropImpliedNoteProps removes the settings' w:footnotePr or
    /// w:endnotePr (for notes relationship type rel) that a note writer
    /// added with the notes part it made (marked implied), when the part
    /// goes again. It declares what it changes.
    pub(crate) fn drop_implied_note_props(&self, rel: &str) -> gostd::Result<()> {
        let settings = self.settings_part()?;
        if settings.is_empty() {
            return Ok(());
        }
        let Some(root) = self.tree(&settings)?.root() else {
            return Ok(());
        };
        let Some(k) = NOTE_KINDS.iter().find(|k| ooxml_ctypes::is(rel, k.rel)) else {
            return Ok(());
        };
        match docx_model::child_w(root, &format!("{}Pr", k.note)) {
            Some(pr) if self.implied(pr) => self.core.part(&settings)?.remove_node(pr),
            _ => Ok(()),
        }
    }
}

gostd::sentinel! {
    /// errUnknownRefs is otherRefs' error for a part that may hold note
    /// references and cannot be read (contract section 10).
    pub(crate) fn err_unknown_refs = "docx edit: a part that may hold note references cannot be read"
}
