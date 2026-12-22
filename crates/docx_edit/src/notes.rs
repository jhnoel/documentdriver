use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// NotesPart returns the main document's notes part of relationship type
    /// rel (ctypes.RelFootnotes or ctypes.RelEndnotes: the first part its
    /// relationships of that type name that the package holds), and false
    /// when it has none.
    pub fn notes_part(&self, rel: &str) -> std::result::Result<Option<String>, gostd::Error> {
        todo!()
    }

    /// MissingNotesPart returns an *UnreadablePartError when the main
    /// document has a relationship of type rel whose part the package does
    /// not hold, and nil otherwise: adding a notes part beside it would add
    /// a second relationship of the type, a new defect, so the notes part is
    /// the operation's unreadable target.
    pub fn missing_notes_part(&self, rel: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
