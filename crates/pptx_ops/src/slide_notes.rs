use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SlideSetSpeakerNotes is slide.set_speaker_notes: the slide's speaker notes, the text
/// of its notes slide's body placeholder (p:ph type="body"), are made to
/// show HTML, through text.set's writer. A slide without a notes slide
/// gets one made from the deck's notes master; "" (or any HTML that is
/// one empty paragraph) on such a slide writes nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideSetSpeakerNotes {
    pub slide: String,
    pub html: String,
}

impl Op for SlideSetSpeakerNotes {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl SlideSetSpeakerNotes {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }
}

/// notesSlideXML is a new notes slide: PowerPoint's own, derived from
/// ppt/notesSlides/notesSlide1.xml of the PowerPoint 16 deck
/// shapecrawler/ShapeCrawler.Tests/Assets/018.pptx in the corpus (sha256
/// 022b101c142addb9ddc747fab5dfae9d52bd123f507d2554b78778f4c1fa2221):
/// its prolog, root, group properties and its "Slide Image Placeholder
/// 1" (p:ph type="sldImg") and "Notes Placeholder 2" (p:ph type="body"
/// idx="1") shapes byte for byte, which are also the placeholder
/// references 688 of the corpus's 700 PowerPoint notes body placeholders
/// carry (whatever idx the notes master gives its own), less its slide
/// number placeholder, the end-of-paragraph language and colour of the
/// empty notes paragraph, and its p14:creationId extension (optional, as
/// the PowerPoint 16 deck libreoffice-core/sd/qa/unit/data/pptx/
/// tdf104788.pptx shows).
// PORT: the Go variable notesSlideXML (slide_notes.go:43); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn notes_slide_xml() -> Vec<u8> {
    todo!()
}

impl SlideSetSpeakerNotes {
    /// apply makes the slide's notes show the operation's HTML.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl Tx {
    /// notesSlideOf returns the notes slide part of the slide ("" when it
    /// has none), refusing a slide with several notes slide relationships or
    /// one whose target is missing: a new notes slide beside it would leave
    /// two.
    pub(crate) fn notes_slide_of(&self, part: &str, rels: &opc::Rels) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// addNotesSlide makes the slide a notes slide from notesSlideXML under
    /// the next free /ppt/notesSlides/notesSlideN.xml, related to the deck's
    /// notes master and back to the slide as PowerPoint relates them (rId1
    /// the notes master, rId2 the slide), and returns its name. It refuses a
    /// deck without a notes master (the tool does not invent one), with
    /// several, a notes master that cannot be read or has no body
    /// placeholder for the notes to take their place and look from, and a
    /// strict deck (the template is transitional).
    pub(crate) fn add_notes_slide(&self, slide: &str, rels: &opc::Rels) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// notesMasterBody refuses a notes master that cannot be read or has no
    /// body placeholder: the new notes slide's body placeholder has no
    /// position or text style of its own and takes both from the master's.
    pub(crate) fn notes_master_body(&self, master: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// NotedSlides returns the addresses of the slides slide.set_speaker_notes
    /// wrote, in order (a slide may repeat).
    pub fn noted_slides(&self) -> Vec<String> {
        todo!()
    }
}
