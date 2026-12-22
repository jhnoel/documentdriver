use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SlideName is a slide part's address as read shows it:
/// /ppt/slides/slide3.xml is slide3.
pub fn slide_name(part: &str) -> String {
    todo!()
}

impl Workspace {
    /// PresentationRegion opens a region over the whole presentation part
    /// (the edit core's Workspace.Part) for the slide operations: its slide
    /// list, custom shows and sections may change through the region's
    /// structural verbs. The part has no shape tree, so the verifier holds
    /// it as a whole part; nothing else in it is changed by them.
    pub fn presentation_region(&self) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        todo!()
    }

    /// SlidesChanged forgets the slide list read so far, so that the next
    /// Slides or SlidePart reads the list as an operation that deleted or
    /// moved a slide left it.
    pub fn slides_changed(&self) {
        todo!()
    }

    /// PartRegion opens a region over the whole of part (the edit core's
    /// Workspace.Part) for a slide operation that changes a part with no
    /// shape tree beside the presentation: the comment authors' lastIdx
    /// when slide.duplicate copies comments.
    pub fn part_region(&self, part: &str) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        todo!()
    }
}
