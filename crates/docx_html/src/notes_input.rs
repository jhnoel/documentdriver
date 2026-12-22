use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// noteRef lowers read's reference to a note: its kind and the id of its
/// note in the document's <aside data-notes>. The label it holds is
/// derived (the note's number), so it is not read.
pub(crate) fn note_ref(n: &htmlx::Node, inline: bool) -> std::result::Result<Vec<Ev>, gostd::Error> {
    todo!()
}

/// newNoteMark lowers <opaque data-kind="note-mark"> without data-ref in
/// a note of an <aside data-notes>: the mark of a new note (ruling B33),
/// which has nothing of the input to name. It is a placeholder atom with
/// no address, which the note writer drops where it opens the note's
/// first paragraph and refuses anywhere else.
pub(crate) fn new_note_mark(inline: bool) -> std::result::Result<Vec<Ev>, gostd::Error> {
    todo!()
}

impl Lower {
    /// notes lowers read's <aside data-notes>: each of its <div
    /// data-note-body data-note-id> children is a note event around the
    /// note's blocks.
    pub(crate) fn notes(&mut self, n: &htmlx::Node, inline: bool) -> std::result::Result<Vec<Ev>, gostd::Error> {
        todo!()
    }
}
