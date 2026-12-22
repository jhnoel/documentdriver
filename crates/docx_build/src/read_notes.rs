use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NoteError refuses read's notes markup as a whole, at At: the path
/// after the html field, "<aside>" for a note, "<sup>" for a reference.
/// It is a refusal of the content (errors.Is ErrContent).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct NoteError {
    pub at: String,
    pub msg: String,
}

impl gostd::ErrorValue for NoteError {
    fn message(&self) -> String {
        todo!()
    }
    fn is_target(&self, target: &gostd::Error) -> bool {
        todo!()
    }
}

/// InNoteError is a refusal of the content of one note of read's notes
/// markup, Err, which keeps its own path (an element, an attribute); its
/// message names the note.
#[derive(Clone, Debug)]
pub struct InNoteError {
    pub kind: NoteKind,
    pub id: String,
    pub err: gostd::Error,
}

impl gostd::ErrorValue for InNoteError {
    fn message(&self) -> String {
        todo!()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        todo!()
    }
}

impl InNoteError {
    /// Prefix is what the message of a refusal in the note starts with.
    pub fn prefix(&self) -> String {
        todo!()
    }
}

/// noteKey names a note of read's markup: its kind and data-note-id.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NoteKey {
    pub(crate) kind: NoteKind,
    pub(crate) id: String,
}

/// ReadNotesOptions are what the caller of NewReadNotes checks.
#[derive(Clone, Default)]
pub struct ReadNotesOptions {
    /// Para checks the properties of a note's paragraph (in its tables'
    /// cells too), the style above all: nil accepts any.
    pub para: Option<Rc<dyn Fn(&docx_html::ParaAttrs) -> std::result::Result<(), gostd::Error>>>,
    /// Fresh makes a note paragraph's atoms new content (dropping read's
    /// addresses, refusing what cannot be new); nil leaves them as they
    /// are, for AddBlocks to check.
    pub fresh: Option<Rc<dyn Fn(&[docx_html::Atom]) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error>>>,
    /// NoTables, when set, refuses writing a note that holds a table,
    /// with this message (at the aside).
    pub no_tables: String,
}

/// ReadNotes are the notes of read's <aside data-notes>, by kind and id,
/// each written once where its reference stands (Write).
#[derive(Clone, Default)]
pub struct ReadNotes {
    pub(crate) by_id: std::collections::BTreeMap<NoteKey, Rc<ReadNote>>,
    pub(crate) order: Vec<NoteKey>,
    pub(crate) no_tables: String,
}

/// readNote is one note to write: its blocks (the first paragraph's
/// content after the note mark), and whether a reference has written it.
#[derive(Clone, Default)]
pub(crate) struct ReadNote {
    pub(crate) blocks: Vec<NoteBlock>,
    pub(crate) used: Cell<bool>,
}

/// NewReadNotes checks and lowers the notes of read's <aside
/// data-notes>: footnotes and endnotes of one or more paragraphs, the
/// first opening with its note mark. A note's dialect error, a second
/// note of a kind with an id, a note with no paragraph or opening with a
/// table, a note whose first paragraph does not open with its mark
/// (NoteError) and content that cannot be built (InNoteError) are
/// refused.
pub fn new_read_notes(notes: &[docx_html::Note], opt: &ReadNotesOptions) -> std::result::Result<Rc<ReadNotes>, gostd::Error> {
    todo!()
}

/// noteBlocks returns the blocks of note k: the first is a paragraph that
/// opens with its note mark, which is dropped (the note writer writes
/// it); the paragraphs after it, in the note or in its tables' cells,
/// hold no mark.
pub(crate) fn note_blocks(k: &NoteKey, blocks: &[Block], opt: &ReadNotesOptions) -> std::result::Result<Vec<NoteBlock>, gostd::Error> {
    todo!()
}

/// notePara checks the properties of a paragraph of note k (opt.Para).
pub(crate) fn note_para(k: &NoteKey, a: &docx_html::ParaAttrs, opt: &ReadNotesOptions) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// fresh is a paragraph's atoms of note k as new content (opt.Fresh).
pub(crate) fn fresh(k: &NoteKey, atoms: &[docx_html::Atom], opt: &ReadNotesOptions) -> std::result::Result<Vec<docx_html::Atom>, gostd::Error> {
    todo!()
}

/// noteTable checks the cells of a table in note k, nested tables
/// included, as the note's own paragraphs are checked.
pub(crate) fn note_table(k: &NoteKey, t: &Table, opt: &ReadNotesOptions) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// markInRevision refuses a note mark of note k inside <del> or <ins>,
/// naming the mark: a new note's mark carries no revision markup, and the
/// note writer, which writes the mark itself, would drop the revision.
pub(crate) fn mark_in_revision(k: &NoteKey, items: &[docx_html::Item]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// secondMark refuses a new note's mark (<opaque data-kind="note-mark">
/// without data-ref, ruling B33) among atoms of note k other than the one
/// opening its first paragraph: a note has one mark. A mark with read's
/// data-ref there is a placeholder, refused as such by the note writer.
pub(crate) fn second_mark(k: &NoteKey, atoms: &[docx_html::Atom]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// isNoteMark reports whether a is read's placeholder for a note's mark,
/// outside a link or field (a new note's mark is neither).
pub(crate) fn is_note_mark(a: &docx_html::Atom) -> bool {
    todo!()
}

impl ReadNotes {
    /// Writer returns the Options.ReadNote that writes, through w, the note
    /// of the kind a reference names and returns its reference. A reference
    /// naming no note, and a second reference to one note, are refused at
    /// the reference (NoteError); a refusal of the note's content is an
    /// InNoteError.
    pub fn writer(self: &Rc<Self>, w: &Rc<Notes>) -> Rc<dyn Fn(NoteKind, &str) -> std::result::Result<Note, gostd::Error>> {
        todo!()
    }

    /// Unreferenced refuses the first note no reference wrote (at the
    /// aside); nil when every note was written.
    pub fn unreferenced(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
