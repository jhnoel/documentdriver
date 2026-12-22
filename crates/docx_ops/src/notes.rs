use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// noteWriter returns the build.Options.Note of an operation writing into
    /// paragraph p of part: a note writer over the workspace (notesIn), or a
    /// refusal naming why p cannot hold a note.
    pub(crate) fn note_writer(&self, part: &str, p: Node, id: &str) -> Rc<dyn Fn(docx_build::NoteKind, &[docx_html::Atom]) -> std::result::Result<docx_build::Note, gostd::Error>> {
        todo!()
    }

    /// notesIn returns the note writer of an operation writing into
    /// paragraph p of part (address id), or, when p cannot hold a note, nil
    /// and the message refusing one.
    pub(crate) fn notes_in(&self, part: &str, p: Node, id: &str) -> (Option<Rc<docx_build::Notes>>, String) {
        todo!()
    }
}

/// readNoteWriter returns the build.Options.ReadNote that writes the
/// notes of read (a value's <aside data-notes>; nil for none) through w,
/// or, when w is nil, refuses every reference with msg, at the reference.
pub(crate) fn read_note_writer(w: Option<&Rc<docx_build::Notes>>, msg: &str, read: Option<&Rc<docx_build::ReadNotes>>) -> Rc<dyn Fn(docx_build::NoteKind, &str) -> std::result::Result<docx_build::Note, gostd::Error>> {
    todo!()
}

/// refuseNote returns a note writer that refuses every note with msg, at
/// the note's element.
pub(crate) fn refuse_note(msg: &str) -> Rc<dyn Fn(docx_build::NoteKind, &[docx_html::Atom]) -> std::result::Result<docx_build::Note, gostd::Error>> {
    todo!()
}

/// parseRejection is the refusal of an html value that does not parse:
/// invalid_operation at field, at field<endnote> for an endnote, or at
/// field@attr for an attribute's value (html.AttrError).
pub(crate) fn parse_rejection(err: &gostd::Error, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
