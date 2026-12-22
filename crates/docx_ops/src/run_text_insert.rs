use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// InsertText is text.insert (the contract's own; docxdriver has no counterpart).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct InsertText {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "select", doc = "Insert just before or after this text; omitted, at the start (`before`) or end (`after`) of the paragraph.", default_ = "null")]
    pub select: Option<String>,
    #[tag(json = "occurrence", default_ = "null")]
    pub occurrence: Option<Whole>,
    #[tag(json = "position")]
    pub position: InsertPosition,
    #[tag(json = "with", doc = "Plain text: a tab is \\t, a line break \\n; no U+FFFC. One of with and html.", default_ = "null")]
    pub with: Option<String>,
    #[tag(json = "html", doc = "Instead of with: inline HTML of text, <footnote> and <endnote> elements (a <br> is a line break). Each <footnote> or <endnote>, whose content is the note's inline content, is a new note with its reference there. Text takes the run properties with's would.", default_ = "null")]
    pub html: Option<String>,
}

impl Spec for InsertText {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTextInsert is text.insert's entry in the operation table.
// PORT: the Go variable opTextInsert (run_text_insert.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_text_insert() -> OpDef {
    todo!()
}

impl InsertText {
    /// Run inserts plain text at an insertion point of the paragraph's final
    /// view (docs/contract.md, section 6): just before or after the selected
    /// text, or at the start or end of the paragraph. The new text is one run
    /// wearing the run properties of the text before the point (else after
    /// it; breaks passed over, typingRPr), recorded as a tracked insertion; inside or beside the author's own
    /// pending insertion it joins that insertion. It is text.replace of an
    /// empty range: the text around the point is never rewritten, so the
    /// direct-mode guard of a replacement does not apply. With html, the text
    /// and the references of new footnotes and endnotes (insertPieces) go in
    /// at the point as one insertion, the notes into their notes parts.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
