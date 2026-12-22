use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// noteRefAttr is the attribute every note reference of the markup
/// carries (<sup data-note="footnote" data-note-id="N">): markup without
/// it references no note.
pub(crate) const NOTE_REF_ATTR: &str = "data-note=\"";

/// noteIndex finds the note bodies of a render's asides (Rendered.Notes)
/// by kind and id, for withNotes. A body's markup is put through the
/// render's form when first asked for, once.
#[derive(Clone)]
pub(crate) struct NoteIndex {
    pub(crate) r: Rc<Rendered>,
    pub(crate) form: Rc<dyn Fn(&str) -> String>,
    /// at is each note's index in r.Notes, by kind and its id as the
    /// markup's attributes write it (escapeAttr).
    pub(crate) at: std::collections::BTreeMap<[String; 2], i64>,
    /// body is each note's markup through form, by index in r.Notes,
    /// once asked for.
    pub(crate) body: std::collections::BTreeMap<i64, String>,
}

/// newNoteIndex indexes the note bodies of r, whose markup form turns
/// into the agent form (the identity for an agent render).
pub(crate) fn new_note_index(r: &Rc<Rendered>, form: Rc<dyn Fn(&str) -> String>) -> NoteIndex {
    todo!()
}

impl NoteIndex {
    /// withNotes returns markup followed by the asides read writes after the
    /// sections, cut to the notes markup references (ruling B43): for each
    /// kind with such a note, a line <aside data-notes="kind"> holding those
    /// notes' bodies (<div data-note-body>) in the order read shows them,
    /// each once. A reference to a note read shows no body of adds nothing;
    /// markup that references no shown note is returned as it is.
    pub(crate) fn with_notes(&mut self, markup: &str) -> String {
        todo!()
    }
}
