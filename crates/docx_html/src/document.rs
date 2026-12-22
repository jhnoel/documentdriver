use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Chrome is a header or footer slot authored at the start of a section.
#[derive(Clone, Default)]
pub struct Chrome {
    /// "hdr" or "ftr"
    pub scope: String,
    /// "default", "first" or "even"
    pub kind: String,
    /// empty for an empty slot
    pub items: Vec<Item>,
    /// the slot's dialect error, if any
    pub err: Option<gostd::Error>,
}

/// Section is one section of document HTML.
#[derive(Clone, Default)]
pub struct Section {
    /// <section first-page>
    pub title_page: bool,
    pub slots: Vec<Chrome>,
    pub body: Vec<Item>,
    /// the body's dialect error, if any
    pub body_err: Option<gostd::Error>,
    /// BodyBlank reports a body with no content at all (whitespace only).
    pub body_blank: bool,
}

/// Note is one note of read's <aside data-notes>: its kind, its id (the
/// data-note-id its references carry) and its content as blocks.
#[derive(Clone, Default)]
pub struct Note {
    pub endnote: bool,
    pub id: String,
    pub items: Vec<Item>,
    /// the note's dialect error, if any
    pub err: Option<gostd::Error>,
}

/// ParseDocument is ParseDocumentNotes for a caller that takes no notes:
/// a document holding <aside data-notes> is refused.
pub fn parse_document(input: &str, eq: Rc<dyn Fn(&str, bool) -> std::result::Result<String, gostd::Error>>) -> std::result::Result<Vec<Section>, gostd::Error> {
    todo!()
}

/// ParseDocumentNotes lowers document HTML and splits it into sections and
/// the notes of its <aside data-notes> elements, in document order. A
/// lowering error fails the whole document; the dialect errors of each
/// piece are returned with the piece.
pub fn parse_document_notes(input: &str, eq: Rc<dyn Fn(&str, bool) -> std::result::Result<String, gostd::Error>>) -> std::result::Result<(Vec<Section>, Vec<Note>), gostd::Error> {
    todo!()
}

/// takeNotes takes the notes of a lowered <aside data-notes> (open, then
/// rest up to its close) and returns them and the events after it. The
/// lowering emits the aside whole, with no aside inside it.
pub(crate) fn take_notes(open: &Ev, rest: &[Ev]) -> (Vec<Note>, Vec<Ev>) {
    todo!()
}

/// isNewline reports whether r is a newline.
pub(crate) fn is_newline(r: char) -> bool {
    todo!()
}

/// hasTagAttr reports whether attrs contains an attribute named name.
pub(crate) fn has_tag_attr(attrs: &[TagAttr], name: &str) -> bool {
    todo!()
}

/// trimEvents trims runes matching cut from the start (or, with end, the
/// end) of the text at that edge of the stream, as str::trim_start_matches
/// would on the serialised form.
pub(crate) fn trim_events(evs: &[Ev], cut: &mut dyn FnMut(char) -> bool, end: bool) -> Vec<Ev> {
    todo!()
}
