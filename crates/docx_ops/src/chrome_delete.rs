use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// deleteStory is header.delete and footer.delete (headers.rs
    /// clear_chrome_typed): the section's explicit story of kind goes.
    /// Directly, its reference is removed (the section then inherits the
    /// previous section's story of that kind, as Word shows it). Word tracks
    /// a story's content, never its reference, so track mode deletes the
    /// story's content as tracked changes and leaves the story, empty once
    /// accepted (EmptiesStory); that is what removing it shows only in the
    /// first section, so a later section's is refused in track mode. A
    /// reference this plan made goes in either mode, as its making was not
    /// tracked either (the new part then goes at the end of the plan,
    /// edit.DropUnused), with the w:titlePg a first-page story's making
    /// implied, and the w:evenAndOddHeaders an even-page one's implied once
    /// no section has an even-page story.
    pub(crate) fn delete_story(self: &Rc<Self>, c: &Chrome, at: Option<&SectionAddress>, k: Option<&ChromeKind>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
