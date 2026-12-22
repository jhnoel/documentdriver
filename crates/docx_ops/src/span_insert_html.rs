use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// htmlPiece is one piece of text.insert's html: text (tabs and line
/// breaks as "\t" and "\n") or a new note's body and kind.
#[derive(Clone, Default)]
pub(crate) struct HtmlPiece {
    pub(crate) text: String,
    pub(crate) note: Vec<docx_html::Atom>,
    pub(crate) kind: docx_build::NoteKind,
    /// isNote tells an empty note from text.
    pub(crate) is_note: bool,
}

/// insertPieces parses text.insert's html into pieces, refusing whatever
/// is not text, a line break, a tab, a footnote or an endnote.
pub(crate) fn insert_pieces(s: &str) -> std::result::Result<Vec<HtmlPiece>, gostd::Error> {
    todo!()
}

impl Env {
    /// insertPieces inserts pieces at final-view character point of t's
    /// paragraph: the text wearing the run properties of the text before the
    /// point (else after it), as insertText gives them, and each new note's
    /// reference, as one insertion. No pieces write nothing. A point that
    /// cannot be isolated is refused at field, the field that placed it.
    pub(crate) fn insert_pieces(&self, t: &TextTarget, point: i64, pieces: &[HtmlPiece], field: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
