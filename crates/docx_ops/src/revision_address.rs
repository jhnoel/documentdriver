use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// revisionMatch is one revision a revision address may name: its part,
/// that part's working tree and the revision element.
#[derive(Clone)]
pub(crate) struct RevisionMatch {
    pub(crate) part: String,
    pub(crate) x: Rc<docx_model::XML>,
    pub(crate) rev: Node,
}

impl Env {
    /// revisionAt resolves the revision address `revision:number` as read
    /// --kind revisions lists and numbers revisions (docs/contract.md, section
    /// 6; rulings B39 and B46): number is a stored w:id, with "~k" for the kth
    /// listed revision with that id. The list is revise.Revisions over the
    /// body (x), then over the header and footer parts the sections use
    /// (view.ChromePartNames), then over the footnotes and endnotes parts,
    /// keeping the revisions inside a note read shows (noteFilter); revisionAt
    /// returns the kth of them whose w:id is the id, with its part and tree.
    /// It counts against the document as it stands, so `~k` is positional,
    /// as for a repeated paragraph id. Fewer than k is not_found; an id only
    /// notes read does not show hold is operation_failed (ruling R3).
    /// revision.accept, revision.reject and revision.convert_to_formatting
    /// resolve alike. The notes are rendered only when the body and the
    /// headers and footers hold fewer than k revisions with the id and a
    /// notes part has one.
    pub(crate) fn revision_at(
        &self,
        snap: &Rc<docx_model::Package>,
        main: &str,
        x: &docx_model::XML,
        number: &str,
    ) -> std::result::Result<(String, Rc<docx_model::XML>, Node), gostd::Error> {
        let missing = || reject("not_found", "at", format!("revision not found: {number}"));
        let (id, k) = split_revision_number(number);
        if k < 1 {
            return Err(missing());
        }
        let chrome = docx_view::chrome_part_names(snap, x);
        let mut parts = vec![main.to_string()];
        parts.extend(chrome.iter().cloned());
        let mut found = self.revisions_with_id(&parts, main, x, &id);
        if (found.len() as i64) < k {
            let stories = self.revision_story_parts(snap, x)?;
            let in_notes = self.revisions_with_id(
                stories.get(chrome.len()..).unwrap_or_default(),
                main,
                x,
                &id,
            );
            if !in_notes.is_empty() {
                let shown = self.note_filter(snap)?;
                found.extend(in_notes.iter().filter(|c| shown.holds(c.rev)).cloned());
                if found.is_empty() {
                    return Err(unshown_note_revision(number));
                }
            }
        }
        let c = found.into_iter().nth(k as usize - 1).ok_or_else(missing)?;
        Ok((c.part, c.x, c.rev))
    }
}

/// splitRevisionNumber returns the stored id and the k of a revision
/// number as read shows it ("7" is 7 and 1, "7~2" is 7 and 2); the
/// decoder has checked its form (isRevisionNumber).
pub(crate) fn split_revision_number(number: &str) -> (String, i64) {
    let Some((id, dup)) = number.split_once('~') else {
        return (number.into(), 1);
    };
    match gostd::strconv::atoi(dup) {
        Ok(n) if n >= 2 => (id.into(), n),
        _ => (id.into(), 0),
    }
}

impl Env {
    /// revisionsWithID returns the revisions revise.Revisions lists in parts,
    /// in order, whose w:id is id; main is the main part, whose working tree
    /// is x.
    pub(crate) fn revisions_with_id(
        &self,
        parts: &[String],
        main: &str,
        x: &docx_model::XML,
        id: &str,
    ) -> Vec<RevisionMatch> {
        let mut out = Vec::new();
        for name in parts {
            let sx = if name == main {
                Some(Rc::new(*x))
            } else {
                self.part(name)
            };
            let Some(sx) = sx else {
                continue;
            };
            for n in docx_revise::revisions(docx_revise::scope(&sx)) {
                if docx_model::attr(n, "id").is_some_and(|v| v == id) {
                    out.push(RevisionMatch {
                        part: name.clone(),
                        x: sx.clone(),
                        rev: n,
                    });
                }
            }
        }
        out
    }
}

/// unshownNoteRevision is the refusal of a revision address whose only
/// revisions are in notes read does not show (ruling R3).
pub(crate) fn unshown_note_revision(id: &str) -> gostd::Error {
    reject(
        "operation_failed",
        "at",
        format!(
            "revision {id} is in a footnote or endnote read does not show (nothing references it)"
        ),
    )
}

impl Env {
    /// noteFilter returns the notes read shows in the working document
    /// (view.NotesShownOf over the working package, snap, with
    /// math.OMMLToLaTeX), whose Holds places a note revision among those a
    /// revision address counts. It renders the document, so
    /// revisionAt asks only once a notes part has a revision with the id.
    pub(crate) fn note_filter(
        &self,
        snap: &Rc<docx_model::Package>,
    ) -> std::result::Result<docx_view::ShownNotes, gostd::Error> {
        let d = docx_model::new_document(snap, self.source)?;
        docx_view::notes_shown_of(
            &d,
            &docx_view::Options {
                equation: Some(Rc::new(|n: Node| docx_math::omml_to_la_te_x(n))),
                section_inventory: true,
                ..Default::default()
            },
        )
    }
}
