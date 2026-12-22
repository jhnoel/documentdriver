use crate::*;
use std::borrow::Cow;
use std::collections::HashMap;

/// noteRefAttr is the attribute every note reference of the markup
/// carries (<sup data-note="footnote" data-note-id="N">): markup without
/// it references no note.
pub(crate) const NOTE_REF_ATTR: &str = "data-note=\"";

/// noteIndex finds the note bodies of a render's asides (Rendered.Notes)
/// by kind and id, for withNotes. A body's markup is put through the
/// render's form when first asked for, once.
pub(crate) struct NoteIndex<'a> {
    pub(crate) r: &'a Rendered,
    pub(crate) form: &'a dyn Fn(&str) -> String,
    /// at is each note's index in r.Notes, by kind and its id as the
    /// markup's attributes write it (escapeAttr).
    pub(crate) at: HashMap<(&'a str, Cow<'a, str>), usize>,
    /// body is each note's markup through form, by index in r.Notes,
    /// once asked for.
    pub(crate) body: HashMap<usize, String>,
}

/// newNoteIndex indexes the note bodies of r, whose markup form turns
/// into the agent form (the identity for an agent render).
pub(crate) fn new_note_index<'a>(
    r: &'a Rendered,
    form: &'a dyn Fn(&str) -> String,
) -> NoteIndex<'a> {
    let at = r
        .notes
        .iter()
        .enumerate()
        .map(|(i, n)| ((n.kind.as_str(), escape_attr(&n.id)), i))
        .collect();
    NoteIndex {
        r,
        form,
        at,
        body: HashMap::new(),
    }
}

impl NoteIndex<'_> {
    /// withNotes returns markup followed by the asides read writes after the
    /// sections, cut to the notes markup references (ruling B43): for each
    /// kind with such a note, a line <aside data-notes="kind"> holding those
    /// notes' bodies (<div data-note-body>) in the order read shows them,
    /// each once. A reference to a note read shows no body of adds nothing;
    /// markup that references no shown note is returned as it is.
    pub(crate) fn with_notes(&mut self, markup: &str) -> String {
        let mut out = markup.to_string();
        let r = self.r;
        if r.notes.is_empty() || !markup.contains(NOTE_REF_ATTR) {
            return out;
        }
        let mut shown = vec![false; r.notes.len()];
        for t in scan_tags(markup).iter().filter(|t| t.name == "sup") {
            if let (Some(kind), Some(id)) = (t.get("data-note"), t.get("data-note-id"))
                && let Some(&i) = self.at.get(&(kind, Cow::Borrowed(id)))
            {
                shown[i] = true;
            }
        }
        let mut kind = "";
        for (i, n) in r.notes.iter().enumerate().filter(|&(i, _)| shown[i]) {
            if n.kind != kind {
                if !kind.is_empty() {
                    out.push_str("</aside>");
                }
                kind = &n.kind;
                put(&mut out, &["\n<aside data-notes=\"", kind, "\">"]);
            }
            let form = self.form;
            out.push_str(
                self.body
                    .entry(i)
                    .or_insert_with(|| form(&r.html[n.start as usize..n.end as usize])),
            );
        }
        if !kind.is_empty() {
            out.push_str("</aside>");
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn asides_hold_the_referenced_notes() {
        let note = |kind: &str, id: &str, start, end| NoteSpan {
            kind: kind.into(),
            id: id.into(),
            start,
            end,
        };
        let r = Rendered {
            html: "<a/><b/><c/>".into(),
            notes: vec![
                note("footnote", "1", 0, 4),
                note("footnote", "2", 4, 8),
                note("endnote", "1", 8, 12),
            ],
            ..Default::default()
        };
        let mut x = new_note_index(&r, &str::to_uppercase);
        let m = r#"<sup data-note="endnote" data-note-id="1">1</sup><sup data-note="footnote" data-note-id="2">2</sup>"#;
        let asides = "\n<aside data-notes=\"footnote\"><B/></aside>\n<aside data-notes=\"endnote\"><C/></aside>";
        assert_eq!(x.with_notes(m), format!("{m}{asides}"));
        let unknown = r#"<sup data-note="footnote" data-note-id="9">9</sup>"#;
        assert_eq!(x.with_notes(unknown), unknown);
    }
}
