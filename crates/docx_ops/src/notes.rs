use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

impl Env {
    /// noteWriter returns the build.Options.Note of an operation writing into
    /// paragraph p of part: a note writer over the workspace (notesIn), or a
    /// refusal naming why p cannot hold a note.
    pub(crate) fn note_writer(&self, part: &str, p: Node, id: &str) -> docx_build::NoteFn {
        let (w, msg) = self.notes_in(part, p, id);
        match w {
            Some(w) => Rc::new(move |kind, atoms| w.add(kind, atoms)),
            None => refuse_note(&msg),
        }
    }

    /// notesIn returns the note writer of an operation writing into
    /// paragraph p of part (address id), or, when p cannot hold a note, nil
    /// and the message refusing one.
    pub(crate) fn notes_in(
        &self,
        part: &str,
        p: Node,
        id: &str,
    ) -> (Option<Rc<docx_build::Notes>>, String) {
        if part != self.work().document_part() {
            return (
                None,
                format!(
                    "paragraph {id} is in a header, footer, note or comment; a footnote or endnote can be written only in the document's body text"
                ),
            );
        }
        let mut at = p.parent();
        while let Some(a) = at {
            if docx_model::is_w(a, "txbxContent") {
                return (
                    None,
                    format!(
                        "paragraph {id} is in a text box; Word holds footnotes and endnotes only in the document's body text"
                    ),
                );
            }
            at = a.parent();
        }
        let rev = self.reviser().clone();
        let styler = self.clone();
        let opt = docx_build::NoteOptions {
            track: Some(Rc::new(
                move |h: &Rc<ooxml_edit::Handle>, group: &[Node]| rev.insert(h, group).map(|_| ()),
            )),
            complex_fields: self.mode.0 == MODE_TRACK,
            styles: Some(Rc::new(move |kind: docx_build::NoteKind| {
                let names = kind.style_names();
                for (id, of) in [(names.text_id, "paragraph"), (names.ref_id, "character")] {
                    styler.provide_style("html", id, of)?;
                }
                Ok(())
            })),
        };
        (
            Some(docx_build::new_notes(self.work(), &opt)),
            String::new(),
        )
    }
}

/// readNoteWriter returns the build.Options.ReadNote that writes the
/// notes of read (a value's <aside data-notes>; nil for none) through w,
/// or, when w is nil, refuses every reference with msg, at the reference.
pub(crate) fn read_note_writer(
    w: Option<&Rc<docx_build::Notes>>,
    msg: &str,
    read: Option<&Rc<docx_build::ReadNotes>>,
) -> docx_build::ReadNoteFn {
    let Some(w) = w else {
        let msg = msg.to_string();
        return Rc::new(move |_, _| {
            Err(docx_build::ElementError {
                element: "sup".into(),
                msg: msg.clone(),
            }
            .into())
        });
    };
    // Without notes, every reference names none.
    read.cloned().unwrap_or_default().writer(w)
}

/// refuseNote returns a note writer that refuses every note with msg, at
/// the note's element.
pub(crate) fn refuse_note(msg: &str) -> docx_build::NoteFn {
    let msg = msg.to_string();
    Rc::new(move |kind, _| {
        Err(docx_build::ElementError {
            element: kind.name().into(),
            msg: msg.clone(),
        }
        .into())
    })
}

/// parseRejection is the refusal of an html value that does not parse:
/// invalid_operation at field, at field<endnote> for an endnote, or at
/// field@attr for an attribute's value (html.AttrError).
pub(crate) fn parse_rejection(err: &gostd::Error, field: &str) -> gostd::Error {
    let element = err.with_as(|el: &docx_build::ElementError| el.element.clone());
    if let Some(element) = element.filter(|e| e == "footnote" || e == "endnote") {
        return reject(
            "invalid_operation",
            &format!("{field}<{element}>"),
            err.to_string(),
        );
    }
    let path = docx_html::fault_path(err, field);
    let path = path.as_deref().unwrap_or(field);
    reject("invalid_operation", path, err.to_string())
}
