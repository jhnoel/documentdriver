use crate::*;
use std::rc::Rc;

/// SlideName is a slide part's address as read shows it:
/// /ppt/slides/slide3.xml is slide3.
pub fn slide_name(part: &str) -> String {
    let base = gostd::path::base(part);
    base.strip_suffix(".xml").unwrap_or(base).to_string()
}

impl Workspace {
    /// PresentationRegion opens a region over the whole presentation part
    /// (the edit core's Workspace.Part) for the slide operations: its slide
    /// list, custom shows and sections may change through the region's
    /// structural verbs. The part has no shape tree, so the verifier holds
    /// it as a whole part; nothing else in it is changed by them.
    pub fn presentation_region(&self) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        let pres = self.presentation()?;
        self.core.part(&pres)
    }

    /// SlidesChanged forgets the slide list read so far, so that the next
    /// Slides or SlidePart reads the list as an operation that deleted or
    /// moved a slide left it.
    pub fn slides_changed(&self) {
        self.listed.set(false);
        self.slides.replace(Vec::new());
    }

    /// slide_appended is slides_changed for an operation that only put the
    /// slide part at the end of the list: a list read so far stays, with it.
    pub fn slide_appended(&self, part: &str) {
        if self.listed.get() {
            self.slides.borrow_mut().push(part.to_string());
        }
    }

    /// PartRegion opens a region over the whole of part (the edit core's
    /// Workspace.Part) for a slide operation that changes a part with no
    /// shape tree beside the presentation: the comment authors' lastIdx
    /// when slide.duplicate copies comments.
    pub fn part_region(
        &self,
        part: &str,
    ) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        self.core.part(part)
    }
}
