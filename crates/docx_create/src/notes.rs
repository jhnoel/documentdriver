use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// noteStyle reports whether a note's paragraph may name style id: the
/// template's styles and the note text styles a first note adds.
pub(crate) fn note_style(id: &str) -> bool {
    todo!()
}

/// lowerNotes checks and lowers the notes of read's <aside data-notes>
/// (build.NewReadNotes): a paragraph style a new document's note does not
/// have, and content create cannot build (a placeholder: fresh), are
/// refused at a path into the HTML.
pub(crate) fn lower_notes(notes: &[docx_html::Note]) -> std::result::Result<Rc<docx_build::ReadNotes>, gostd::Error> {
    todo!()
}

/// noteClass refuses a note paragraph whose class names a paragraph style
/// a new document's note does not have.
pub(crate) fn note_class(a: &docx_html::ParaAttrs) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// noteRefusal maps a refusal of read's notes markup (build.NoteError,
/// build.InNoteError) to create's, at a path into the HTML.
pub(crate) fn note_refusal(err: Option<&gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
