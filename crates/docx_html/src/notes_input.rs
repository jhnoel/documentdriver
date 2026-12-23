//! Notes in document HTML (create): read shows a footnote or endnote as a
//! reference, <sup data-note="footnote" data-note-id="N" data-ref>, where
//! it stands, and the note's content in <aside data-notes="footnote">, one
//! <div data-note-body="footnote" data-note-id="N"> per note. Lowered, a
//! reference is a note-ref event (an AtomNote with NoteID) and the aside a
//! notes event around one note event per note, which ParseDocumentNotes
//! takes out of the document.

use crate::*;
use gostd::strconv::quote;

/// noteRef lowers read's reference to a note: its kind and the id of its
/// note in the document's <aside data-notes>. The label it holds is
/// derived (the note's number), so it is not read.
pub(crate) fn note_ref(n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
    let kind = n.attr("data-note").unwrap_or_default(); // checked below
    if kind != "footnote" && kind != "endnote" {
        gostd::bail!(
            "<sup data-note> is \"footnote\" or \"endnote\", not {}",
            quote(kind)
        );
    }
    let Some(id) = n.attr("data-note-id").filter(|id| !id.is_empty()) else {
        gostd::bail!(
            "<sup data-note> needs the data-note-id read gave it, naming its note in <aside data-notes=\"{kind}\">"
        );
    };
    if !inline {
        gostd::bail!("a note reference (<sup data-note>) requires a paragraph");
    }
    Ok(vec![empty_ev(
        "note-ref",
        vec![valued("kind", kind), valued("id", id)],
    )])
}

/// newNoteMark lowers <opaque data-kind="note-mark"> without data-ref in
/// a note of an <aside data-notes>: the mark of a new note (ruling B33),
/// which has nothing of the input to name. It is a placeholder atom with
/// no address, which the note writer drops where it opens the note's
/// first paragraph and refuses anywhere else.
pub(crate) fn new_note_mark(inline: bool) -> gostd::Result<Vec<Ev>> {
    if !inline {
        gostd::bail!("a note mark (<opaque data-kind=\"note-mark\">) requires a paragraph");
    }
    Ok(vec![empty_ev(
        "opaque",
        vec![valued("data-kind", "note-mark")],
    )])
}

impl Lower<'_> {
    /// notes lowers read's <aside data-notes>: each of its <div
    /// data-note-body data-note-id> children is a note event around the
    /// note's blocks. The <aside data-box> read writes after a note holding
    /// a text box is passed over.
    pub(crate) fn notes(&mut self, n: &htmlx::Node, inline: bool) -> gostd::Result<Vec<Ev>> {
        if inline {
            gostd::bail!("<aside> is block content, not inline content");
        }
        if self.in_notes {
            gostd::bail!("<aside data-notes> inside a note");
        }
        if n.attr("data-box").is_some() {
            gostd::bail!(
                "<aside data-box> shows the text of a text box, which html cannot write; edit an existing box's paragraphs by their ids"
            );
        }
        let kind = n.attr("data-notes").unwrap_or_default(); // checked below
        if kind != "footnote" && kind != "endnote" {
            gostd::bail!(
                "<aside> holds read's notes: data-notes=\"footnote\" or \"endnote\", not {}",
                quote(kind)
            );
        }
        self.in_notes = true;
        let out = self.note_bodies(n, kind);
        self.in_notes = false;
        out
    }

    /// note_bodies lowers the notes of kind an <aside data-notes> n holds,
    /// between the aside's open and close events.
    fn note_bodies(&mut self, n: &htmlx::Node, kind: &str) -> gostd::Result<Vec<Ev>> {
        let mut out = vec![open_ev("notes", vec![valued("kind", kind)])];
        for c in kids(n) {
            let tag = tag_of(&c);
            if tag.is_empty() {
                if !is_blank_text(&c) {
                    gostd::bail!(
                        "text directly inside <aside data-notes>; each note is a <div data-note-body>"
                    );
                }
                continue;
            }
            if tag == "aside" && c.attr("data-box").is_some() {
                continue; // a text box of the note, whose placeholder keeps it
            }
            let body = c.attr("data-note-body").unwrap_or_default(); // checked below
            let id = c.attr("data-note-id").unwrap_or_default();
            if tag != "div" || body != kind || id.is_empty() {
                gostd::bail!(
                    "<aside data-notes=\"{kind}\"> holds one <div data-note-body=\"{kind}\" data-note-id=\"N\"> per note, not <{tag}>"
                );
            }
            let evs = self.node(&c, false)?;
            out.push(open_ev("note", vec![valued("id", id)]));
            out.extend(evs);
            out.push(close_ev("note"));
        }
        out.push(close_ev("notes"));
        Ok(out)
    }
}
