use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// bodyParagraph resolves a paragraph address for operation op, which
    /// edits paragraphs of the main document only (env.paragraph). An address
    /// read shows for a paragraph of another story (a header, footer,
    /// footnote, endnote or comment, which textParagraph finds) is refused by
    /// name, operation_failed at at naming the part, never not_found; an
    /// address found nowhere keeps env.paragraph's not_found.
    pub(crate) fn body_paragraph(&self, at: &ParagraphAddress, op: &str) -> std::result::Result<(Node, String), gostd::Error> {
        todo!()
    }
}
