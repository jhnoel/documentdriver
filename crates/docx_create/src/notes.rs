use crate::*;
use docx_build::{InNoteError, NoteError, NoteKind};
use std::rc::Rc;

/// noteStyle reports whether a note's paragraph may name style id: the
/// template's styles and the note text styles a first note adds.
pub(crate) fn note_style(id: &str) -> bool {
    TEMPLATE_STYLES.contains(&id)
        || [NoteKind::FootnoteKind, NoteKind::EndnoteKind]
            .iter()
            .any(|k| k.style_names().text_id == id)
}

/// lowerNotes checks and lowers the notes of read's <aside data-notes>
/// (build.NewReadNotes): a paragraph style a new document's note does not
/// have, and content create cannot build (a placeholder: fresh), are
/// refused at a path into the HTML.
pub(crate) fn lower_notes(
    notes: &[docx_html::Note],
) -> std::result::Result<Rc<docx_build::ReadNotes>, gostd::Error> {
    let opt = docx_build::ReadNotesOptions {
        para: Some(Rc::new(note_class)),
        fresh: Some(Rc::new(fresh)),
        ..Default::default()
    };
    docx_build::new_read_notes(notes, &opt).map_err(note_refusal)
}

/// noteClass refuses a note paragraph whose class names a paragraph style
/// a new document's note does not have.
pub(crate) fn note_class(a: &docx_html::ParaAttrs) -> std::result::Result<(), gostd::Error> {
    if a.class.ok && !note_style(&a.class.v) {
        return Err(unknown_style(a));
    }
    Ok(())
}

/// noteRefusal maps a refusal of read's notes markup (build.NoteError,
/// build.InNoteError) to create's, at a path into the HTML.
pub(crate) fn note_refusal(err: gostd::Error) -> gostd::Error {
    if let Some(refused) = err.with_as(|e: &NoteError| refuse(&format!("html{}", e.at), &e.msg[..]))
    {
        return refused;
    }
    let Some((prefix, inner)) = err.with_as(|e: &InNoteError| (e.prefix(), e.err.clone())) else {
        return err;
    };
    let inner = content_refusal(inner);
    match inner.with_as(|e: &Error| Error {
        msg: prefix + &e.msg,
        ..e.clone()
    }) {
        Some(e) => gostd::Error::of(e),
        None => inner,
    }
}
