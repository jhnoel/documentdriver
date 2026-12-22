use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// asideTag matches an <aside> start tag's opening, in any case.
// PORT: the Go variable asideTag (plan_notes.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn aside_tag() -> Rc<()> {
    todo!()
}

/// SplitNotes splits a paragraph's html value into its content and the
/// <aside data-notes> elements that follow it, as read writes notes after
/// the content they belong to; asides is "" when there are none. An aside
/// followed by other content is refused. A value that is not HTML a
/// fragment parse accepts is returned whole as content, for the content's
/// parse to refuse.
pub fn split_notes(input: &str) -> std::result::Result<(String, String), gostd::Error> {
    todo!()
}

/// ParseFragmentNoteRefs is ParseFragment for a paragraph whose html may
/// carry notes in read's form: a <sup data-note data-note-id> without
/// data-ref is a reference to a new note (an AtomNote with NoteID), whose
/// content the value's <aside data-notes> holds (ParseNotes).
pub fn parse_fragment_note_refs(input: &str, eq: Rc<dyn Fn(&str, bool) -> std::result::Result<String, gostd::Error>>) -> std::result::Result<Vec<Item>, gostd::Error> {
    todo!()
}

/// ParseNotes parses the <aside data-notes> elements SplitNotes took off
/// a paragraph's html into their notes, in order, each with its content
/// as blocks (or its dialect error). Anything but an aside is refused.
pub fn parse_notes(asides: &str, eq: Rc<dyn Fn(&str, bool) -> std::result::Result<String, gostd::Error>>) -> std::result::Result<Vec<Note>, gostd::Error> {
    todo!()
}
