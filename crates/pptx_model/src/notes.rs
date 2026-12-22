use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Notes is a slide's speaker notes as read shows them: the text of its
/// notes slide's body placeholder (p:ph type="body"), in the text grammar
/// text.set and slide.set_speaker_notes take.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Notes {
    /// Part is the notes slide part; "" when the slide has none, and then
    /// read shows no notes.
    pub part: String,
    /// HTML is the body placeholder's text, when Shown.
    pub html: String,
    pub shown: bool,
    /// Reason says why a notes slide's text is not shown (Part set, Shown
    /// false): the part cannot be read, or it has no body placeholder or
    /// several.
    pub reason: String,
}

impl Deck {
    /// Notes reads the speaker notes of the slide part. A defect of the notes
    /// slide is not an error: the notes are left out with a Reason. The error
    /// is for a slide whose own relationships cannot be read.
    pub fn notes(&self, slide: &str) -> std::result::Result<Notes, gostd::Error> {
        todo!()
    }

    /// notesCtx is the text context of a notes slide: colours through its
    /// notes master's colour map and theme (left without a hex when neither
    /// can be read, as a slide without a theme shows them), hyperlinks
    /// through the notes slide's relationships.
    pub(crate) fn notes_ctx(&self, part: &str, root: Node) -> std::result::Result<NotesCtx, gostd::Error> {
        todo!()
    }
}

/// notesCtx resolves a notes body's colours and hyperlinks (text.Ctx).
#[derive(Clone, Default)]
pub(crate) struct NotesCtx {
    pub(crate) cc: pptx_derive::ColorCtx,
    pub(crate) rels: Option<Rc<opc::Rels>>,
}

impl pptx_ops_text::Ctx for NotesCtx {
    fn color(&self, prop: &str, el: Option<Node>) -> Option<String> {
        todo!() // PORT: call the method of the same name
    }
    fn link(&self, rid: &str) -> Option<(String, bool)> {
        todo!() // PORT: call the method of the same name
    }
}

impl NotesCtx {
    /// Color returns the displayed hex of a colour element, or false when
    /// there is no colour element.
    pub fn color(&self, prop: &str, el: impl Into<Option<Node>>) -> Option<String> {
        todo!()
    }

    /// Link returns the target and external flag of a relationship of the
    /// notes slide.
    pub fn link(&self, rid: &str) -> Option<(String, bool)> {
        todo!()
    }
}
