use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// errNoteTables refuses a table in a note a plan writes: track mode
/// cannot record one, and direct mode leaves what track mode then
/// accept leaves (R9).
pub(crate) const ERR_NOTE_TABLES: &str = "a note a plan writes holds paragraphs only (create writes notes with tables)";

/// parseNotesForm is parseParagraph for an html value that may carry
/// notes in read's form: its content, with references to new notes
/// (html.ParseFragmentNoteRefs), and its trailing asides' notes.
pub(crate) fn parse_notes_form(s: &str, inline: &mut dyn FnMut(&[docx_html::Item]) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error>) -> std::result::Result<ParagraphHTML, gostd::Error> {
    todo!()
}

/// keptNote is the note of a reference the html keeps (a placeholder).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct KeptNote {
    pub(crate) kind: docx_build::NoteKind,
    pub(crate) id: String,
    /// ref is the reference's address, data-ref.
    pub(crate) ref_: String,
}

/// keptNoteOf returns the note of placeholder ph, sent back as ref, when
/// it is a note reference.
pub(crate) fn kept_note_of(ph: &docx_model::Placeholder, ref_: &str) -> Option<KeptNote> {
    todo!()
}

/// keptNoteReference refuses, at field, a note reference with read's
/// data-ref among the atoms of a new paragraph (ruling B35): it names a
/// note of the document, which a new paragraph would either reference a
/// second time or copy, and the agent asked for neither. A new note is
/// asked for in plan terms: the reference without data-ref and the
/// note's paragraphs in the value's aside.
pub(crate) fn kept_note_reference(atoms: &[docx_html::Atom], field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Env {
    /// planNotes checks the notes of html value c (field) before anything is
    /// written: create's refusals of the notes themselves (build.NewReadNotes),
    /// a paragraph style the document does not declare, and, for each note of
    /// a reference the html keeps (kept), content other than what read shows
    /// for that note. It returns the notes the html's references write (nil
    /// for none).
    pub(crate) fn plan_notes(&self, c: &ParagraphHTML, field: &str, kept: &[KeptNote]) -> std::result::Result<Option<Rc<docx_build::ReadNotes>>, gostd::Error> {
        todo!()
    }
}

/// sameNote reports whether note b, as the html sends it, is note a as
/// read shows it: the same content, or the same fault of its markup.
pub(crate) fn same_note(a: &docx_html::Note, b: &docx_html::Note) -> bool {
    todo!()
}

impl Env {
    /// shownNotes returns the content of each note of the document as read
    /// shows it now (the working package, earlier operations included), as
    /// ParseNotes lowers read's asides: what a kept note's content is
    /// compared with.
    pub(crate) fn shown_notes(&self) -> std::result::Result<std::collections::BTreeMap<KeptNote, docx_html::Note>, gostd::Error> {
        todo!()
    }
}

/// noteRejection maps a refusal of an html value's notes, or of the
/// content written with them, to the operation's refusal at field: a
/// refusal of the notes as a whole at field<aside> or field<sup>, one of
/// a note's content at its own path with the note named, a reference that
/// cannot stand in the paragraph at field<sup>, anything else as
/// buildRejection maps it.
pub(crate) fn note_rejection(err: &gostd::Error, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// noteContentRejection maps a refusal of a note's content to the
/// operation's: an element at field<element>, an attribute's value at
/// field@attribute, an operation's own refusal as it is, and the rest as
/// buildRejection maps it.
pub(crate) fn note_content_rejection(err: &gostd::Error, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
