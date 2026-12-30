use crate::*;
use ooxml_tree::Node;
use std::collections::HashMap;
use std::rc::Rc;

// Paragraph deletion (docxdriver 0.5.2's delete_paragraphs, typed.rs
// wrap_live_content_in_del, previous_joinable and layout.rs
// adopt_paragraph_properties). A deleted paragraph's live content goes into
// paragraph-local w:del wrappers and its mark is deleted, so accepting
// joins it into the next paragraph. A mark that cannot join forward (the
// last paragraph of the body, one before a table, one ending a section)
// stays; the deletion takes the previous paragraph's mark instead, and the
// paragraph adopts the previous paragraph's properties (its own recorded
// in a w:pPrChange), so accepting leaves no empty paragraph behind.

gostd::sentinel! {
    /// ErrStructuredTag is a deleted paragraph holding a content control
    /// (w:sdt) in its live content: what to delete in it is not determined.
    pub fn err_structured_tag = "the paragraph contains a structured document tag (w:sdt) — paragraph.delete requires unambiguous paragraph content; remove the tag first"
}

impl Reviser {
    /// SetJoin sets the hook called before a paragraph join the reviser makes
    /// moves content (deleting the author's own inserted mark, and accepting a
    /// deleted mark in direct mode): the workspace's JoinParagraphs, which
    /// records the join and moves the identity. Without it joins are not
    /// recorded.
    pub fn set_join(&self, join: JoinFn) {
        *self.join.borrow_mut() = Some(join);
    }
}

/// EndsSection reports whether paragraph p carries a section break
/// (w:pPr/w:sectPr).
pub fn ends_section(p: Node) -> bool {
    docx_model::child_w(p, "pPr").is_some_and(|ppr| docx_model::child_w(ppr, "sectPr").is_some())
}

/// deletable is paragraph content a w:del wraps: runs and equations.
/// A deletion is a run-level wrapper (CT_RunTrackChange), so hyperlinks,
/// fields, smart tags, custom XML, bidi wrappers and insertions are
/// descended into instead; equations at paragraph level are run-level
/// content too (EG_MathContent), deleted with the paragraph.
pub(crate) fn deletable(n: Node) -> bool {
    docx_model::is_w(n, "r")
        || docx_model::is_local(n, "oMath")
        || docx_model::is_local(n, "oMathPara")
}

/// descended are the wrappers whose content is deleted inside them.
pub(crate) static DESCENDED: &[&str] = &[
    "hyperlink",
    "fldSimple",
    "smartTag",
    "customXml",
    "dir",
    "bdo",
    "ins",
    "moveTo",
];

/// isDescended reports whether n is a wrapper to descend into.
pub(crate) fn is_descended(n: Node) -> bool {
    is_any_w(n, DESCENDED)
}

/// holds_structured_tag reports whether the live content of c holds a
/// content control.
fn holds_structured_tag(c: Node) -> bool {
    c.elements_seq()
        .filter(|&n| !docx_model::is_rev_del(n))
        .any(|n| docx_model::is_w(n, "sdt") || is_descended(n) && holds_structured_tag(n))
}

/// ContentBlocker returns ErrStructuredTag when the live content of
/// paragraph p holds a content control. It is checked before anything
/// changes.
pub fn content_blocker(p: Node) -> std::result::Result<(), gostd::Error> {
    if holds_structured_tag(p) {
        Err(err_structured_tag())
    } else {
        Ok(())
    }
}

impl Reviser {
    /// DeleteContent records the deletion of paragraph p's live content,
    /// paragraph-locally (wrap_live_content_in_del): runs and equations go
    /// into w:del wrappers (Delete), inside hyperlinks, fields and other
    /// wrappers that cannot be deleted whole; content inside another author's
    /// insertion gets a nested w:del (Word's edit within an edit), and the
    /// author's own pending insertion is removed outright. Existing deletions
    /// are left as they are, and so are range markers, properties and content
    /// the engine does not know. The paragraph mark is not touched. In
    /// direct mode the content goes with the tracked changes it holds
    /// (settle_whole).
    pub fn delete_content(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        p: Node,
    ) -> std::result::Result<(), gostd::Error> {
        content_blocker(p)?;
        self.settle_whole(h, p)?;
        self.delete_in(h, p)
    }

    /// deleteIn records the deletion of container c's deletable content.
    pub(crate) fn delete_in(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        c: Node,
    ) -> std::result::Result<(), gostd::Error> {
        for n in c.children() {
            if deletable(n) {
                // One w:del per run, as Word writes a deleted paragraph and
                // docxdriver does: each run's deletion is listed alone.
                self.delete(h, &[n])?;
            } else if is_descended(n) {
                // Delete removes the author's own insertion it empties.
                self.delete_in(h, n)?;
            }
        }
        Ok(())
    }
}

/// hasParagraphSibling reports whether some element sibling of p is
/// another paragraph: the walk beside p, before it and after it,
/// following the tree's sibling links (no slice of the parent's
/// children is built).
pub(crate) fn has_paragraph_sibling(p: Node) -> bool {
    let is_other = |n: &Node| *n != p && docx_model::is_w(*n, "p");
    std::iter::successors(docx_model::next_element(p), |&s| {
        docx_model::next_element(s)
    })
    .any(|n| is_other(&n))
        || std::iter::successors(docx_model::prev_element(p), |&s| {
            docx_model::prev_element(s)
        })
        .any(|n| is_other(&n))
}

/// endsStoryAfterTable reports whether p is the last block of its story or
/// cell and a table comes right before it: the paragraph such a table needs
/// after it, which stays, emptied, when its content goes.
fn ends_story_after_table(p: Node) -> bool {
    let block = |n: &Node| !is_any_w(*n, docx_model::BODY_MILESTONES);
    let next = std::iter::successors(docx_model::next_element(p), |&n| {
        docx_model::next_element(n)
    })
    .find(block);
    let prev = std::iter::successors(docx_model::prev_element(p), |&n| {
        docx_model::prev_element(n)
    })
    .find(block);
    next.is_none_or(|n| docx_model::is_w(n, "sectPr")) && docx_model::is_w(prev, "tbl")
}

impl Reviser {
    /// OwnParagraph reports whether paragraph p is wholly the author's pending
    /// insertion, with nothing else to keep (is_own_inserted_paragraph): its
    /// mark is the author's w:ins, it ends no section, another paragraph is
    /// beside it, it is not the last one after a table, and its content is the author's insertions of plain runs
    /// (properties, text, tabs and breaks) and note references (a note the
    /// author wrote with it, which goes with its reference after the plan:
    /// docxedit.Workspace.DropUnreferencedNotes). Deleting it removes it
    /// outright, as Word does.
    pub fn own_paragraph(&self, p: Node) -> bool {
        if !docx_model::paragraph_mark_ins(p).is_some_and(|m| self.own_wrapper(m))
            || ends_section(p)
        {
            return false;
        }
        if !has_paragraph_sibling(p) || ends_story_after_table(p) {
            return false;
        }
        let plain = |run: Node| {
            docx_model::is_w(run, "r")
                && run.elements_seq().all(|leaf| {
                    is_any_w(
                        leaf,
                        &[
                            "rPr",
                            "t",
                            "tab",
                            "br",
                            "footnoteReference",
                            "endnoteReference",
                        ],
                    )
                })
        };
        p.elements_seq()
            .filter(|&c| !docx_model::is_w(c, "pPr"))
            .all(|c| self.own_wrapper(c) && c.elements_seq().all(plain))
    }
}

impl Reviser {
    /// PreviousJoinable returns the paragraph whose mark a deletion of tail
    /// takes when tail's own mark cannot join forward (previous_joinable): the
    /// nearest earlier paragraph, past milestones and the deletion's targets
    /// whose marks are deleted, and in track mode past the paragraphs the
    /// author deleted before, which direct mode has removed by then (R9). It
    /// is nil when that is not a paragraph (a table, the start of the story),
    /// ends a section (joining it would remove the break) or has a revised
    /// mark.
    pub fn previous_joinable(&self, tail: Node, targets: &HashMap<Node, bool>) -> Option<Node> {
        for n in std::iter::successors(tail.prev_sibling(), |s| s.prev_sibling()) {
            if !docx_model::is_element(n) || is_any_w(n, docx_model::BODY_MILESTONES) {
                continue;
            }
            if !docx_model::is_w(n, "p") || ends_section(n) {
                return None;
            }
            if targets.get(&n) == Some(&true) && docx_model::paragraph_mark_del(n).is_some() {
                continue;
            }
            if self.mode == Mode::Track && self.own_deleted_mark(n) && !docx_edit::has_content(n) {
                continue;
            }
            if docx_model::paragraph_mark_ins(n).is_some()
                || docx_model::paragraph_mark_del(n).is_some()
            {
                return None;
            }
            return Some(n);
        }
        None
    }
}

/// pprBase are the children of a paragraph's w:pPr a property snapshot
/// holds: all but the mark's run properties, the section break and a
/// change record.
pub(crate) fn ppr_base(p: Node) -> Vec<Node> {
    docx_model::child_w(p, "pPr").map_or_else(Vec::new, |ppr| base(ppr, RECORD_OF["pPr"].1))
}

/// concat returns the concatenated bytes of nodes.
pub(crate) fn concat(nodes: &[Node]) -> Vec<u8> {
    let mut b = Vec::new();
    for n in nodes {
        b.extend_from_slice(n.bytes().as_ref());
    }
    b
}

impl Reviser {
    /// AdoptProperties gives paragraph target a copy of source's paragraph
    /// properties (adopt_paragraph_properties), recording target's own in a
    /// w:pPrChange when they differ; target's mark run properties and section
    /// break stay. A pending property change of the author's own keeps its
    /// record: the properties before any change (Property). It reports false,
    /// changing nothing, when the properties differ and target already has
    /// another author's pending property change.
    pub fn adopt_properties(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        target: Node,
        source: Node,
    ) -> std::result::Result<bool, gostd::Error> {
        let (old_nodes, next_nodes) = (ppr_base(target), ppr_base(source));
        let (old, next) = (concat(&old_nodes), concat(&next_nodes));
        if old == next {
            return Ok(true);
        }
        let ppr = match docx_model::child_w(target, "pPr") {
            Some(ppr) => match docx_model::child_w(ppr, "pPrChange") {
                Some(rec) if docx_model::attr_or(rec, "author") != self.author => return Ok(false),
                Some(_) => return self.readopt(h, ppr, &old_nodes, &next_nodes).map(|()| true),
                None => ppr,
            },
            None => h
                .ensure_in(target, &docx_edit::w("pPr"))
                .map_err(revise_failed)?,
        };
        let (props, change) = (w_name(ppr, "pPr"), w_name(ppr, "pPrChange"));
        let mut frag = format!("<{props}>").into_bytes();
        frag.extend_from_slice(&next);
        let mut kept = next_nodes;
        for keep in ["rPr", "sectPr"] {
            if let Some(c) = docx_model::child_w(ppr, keep) {
                frag.extend_from_slice(c.bytes().as_ref());
                kept.push(c);
            }
        }
        frag.extend_from_slice(format!("<{change}").as_bytes());
        push_attrs(&mut frag, &self.attrs(|local| w_name(ppr, local)));
        frag.extend_from_slice(format!("><{props}>").as_bytes());
        frag.extend_from_slice(&old);
        frag.extend_from_slice(format!("</{props}></{change}></{props}>").as_bytes());
        let made = parse_one(h, ppr, &frag, "the adopted properties do not parse")?;
        // Every element but the record is a copy: the adopted properties of
        // source's, the mark properties, section break and snapshot of
        // target's own, so faults they had stay theirs.
        let ws = h.workspace();
        ws.record_copy(made, ppr);
        let change = docx_model::child_w(made, "pPrChange");
        for (c, &from) in made.elements().into_iter().zip(&kept) {
            if Some(c) != change {
                ws.record_copy(c, from);
            }
        }
        if let Some(snap) = change.and_then(|c| docx_model::child_w(c, "pPr")) {
            ws.record_copies(snap, &old_nodes);
        }
        h.replace_with(ppr, made).map_err(revise_failed)?;
        if let Some(change) = change {
            self.note(h, change);
        }
        self.note_copies(h, made);
        Ok(true)
    }
}

impl Reviser {
    /// readopt replaces the base properties old of ppr, which holds the
    /// author's property-change record, with copies of next.
    fn readopt(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        ppr: Node,
        old: &[Node],
        next: &[Node],
    ) -> std::result::Result<(), gostd::Error> {
        self.property(h, ppr, &mut || {
            for &c in old {
                h.remove_node(c).map_err(revise_failed)?;
            }
            for &c in next {
                let copy = h.workspace().copy(c).map_err(revise_failed)?;
                // The schema table does not list every child: w15:collapsed.
                h.place_copy(ppr, copy, &docx_edit::w("pPrChange"))
                    .map_err(revise_failed)?;
            }
            Ok(())
        })?;
        self.note_copies(h, ppr);
        Ok(())
    }

    /// ownDeletedMark reports whether the author deleted paragraph p's mark.
    fn own_deleted_mark(&self, p: Node) -> bool {
        docx_model::paragraph_mark_del(p)
            .is_some_and(|m| docx_model::attr_or(m, "author") == self.author)
    }

    /// AdoptedBy returns the deleted paragraph that took live paragraph p's
    /// mark (DeleteParagraphs' tail): p has content and the author deleted its
    /// mark, and the paragraph its text ends in once the deleted marks after
    /// it join has no live content. It is nil when there is none.
    pub fn adopted_by(&self, p: Node) -> Option<Node> {
        if !docx_edit::has_content(p) || !self.own_deleted_mark(p) {
            return None;
        }
        let mut n = p;
        while self.own_deleted_mark(n) {
            n = docx_model::paragraph_join_target(n)
                .filter(|&next| !docx_edit::has_content(next))?;
        }
        Some(n)
    }
}

/// Deletion is what DeleteParagraphs did.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct Deletion {
    /// Marked counts the paragraphs whose content was marked deleted,
    /// Removed the author's own pending paragraphs removed outright.
    pub marked: i64,
    pub removed: i64,
    /// Breaks counts the paragraph marks deleted (the targets' own, and
    /// previous paragraphs' taken for a target that cannot join forward).
    pub breaks: i64,
    /// KeptEmpty counts the targets left as an empty paragraph: their mark
    /// cannot join forward and no previous paragraph can join them.
    pub kept_empty: i64,
    /// Adopted are the targets that took a previous paragraph's mark, in
    /// order.
    pub adopted: Vec<Adoption>,
}

/// Adoption is a deleted paragraph that took the mark and adopted the
/// properties of the previous paragraph, Source.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Adoption {
    pub target: Node,
    pub source: Node,
}

impl Reviser {
    /// DeleteParagraphs deletes paragraphs ps (distinct, in document order,
    /// in the story h covers) as one change (delete_paragraphs): the author's
    /// own pending paragraphs go outright; every other one has its live
    /// content deleted (DeleteContent) and its mark deleted when the next
    /// block is a paragraph it can join and it ends no section. A target whose
    /// mark cannot join forward takes the previous joinable paragraph's mark
    /// instead and adopts that paragraph's properties (AdoptProperties), so
    /// accepting joins the previous paragraph into it: the survivor keeps its
    /// section break and no empty paragraph is left. Content controls are
    /// refused before anything changes.
    pub fn delete_paragraphs(
        &self,
        h: &Rc<ooxml_edit::Handle>,
        ps: &[Node],
    ) -> std::result::Result<Deletion, gostd::Error> {
        let mut d = Deletion::default();
        for &p in ps {
            if !self.own_paragraph(p) {
                content_blocker(p)?;
            }
        }
        let mut targets = HashMap::new();
        let mut tails = Vec::new();
        for &p in ps {
            targets.insert(p, true);
            if self.own_paragraph(p) {
                h.remove_node(p).map_err(revise_failed)?;
                d.removed += 1;
                continue;
            }
            d.marked += 1;
            // A live paragraph whose mark an earlier tail deletion took: once
            // its content goes too, that tail needs the mark before it.
            let adopter = if self.mode == Mode::Track {
                self.adopted_by(p)
            } else {
                None
            };
            self.delete_content(h, p)?;
            if docx_model::paragraph_mark_del(p).is_some() {
                tails.extend(adopter);
                continue;
            }
            if !ends_section(p) && docx_model::paragraph_join_target(p).is_some() {
                self.mark_paragraph(h, p, "del")?;
                d.breaks += 1;
                continue;
            }
            tails.push(p);
        }
        for tail in tails {
            let Some(prev) = self.previous_joinable(tail, &targets) else {
                d.kept_empty += 1;
                continue;
            };
            if !self.adopt_properties(h, tail, prev)? {
                d.kept_empty += 1;
                continue;
            }
            self.mark_paragraph(h, prev, "del")?;
            d.adopted.push(Adoption {
                target: tail,
                source: prev,
            });
            d.breaks += 1;
        }
        Ok(d)
    }
}
