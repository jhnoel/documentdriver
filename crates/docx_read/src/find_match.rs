use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// matcher is find's test of one paragraph: it searches the text read
/// shows under the paragraph's address in the view (shownText) and, for a
/// hit in text the view joined in from another paragraph, records a note
/// naming the paragraph plans address that text in (contract §8).
#[derive(Clone)]
pub(crate) struct Matcher {
    pub(crate) shown: Rc<docx_view::Visibility>,
    pub(crate) view: docx_model::View,
    pub(crate) ids: std::collections::HashMap<Node, String>,
    pub(crate) query: String,
    pub(crate) ignore_case: bool,
    pub(crate) pkg: Rc<docx_model::Package>,
}

impl Matcher {
    /// match returns the text read shows under paragraph p's address and
    /// whether it contains the query; a paragraph read does not show under
    /// its own address is never listed.
    pub(crate) fn match_(&self, p: Node) -> Option<String> {
        todo!()
    }

    /// noteJoined records, for a hit in paragraph p, a note naming each other
    /// paragraph whose text (one of parts, aligned with r.Parts) an occurrence
    /// of needle overlaps: plans address that text in that paragraph, not in
    /// p. parts is nil when the joined texts do not make up the shown text;
    /// then every other paragraph with text is named. An empty query matches
    /// no text, so it is never noted.
    pub(crate) fn note_joined(&self, p: Node, r: &docx_view::Rendering, parts: &[String], fold: &mut dyn FnMut(&str) -> String, needle: &str) {
        todo!()
    }
}

/// shownText returns the text read shows for rendering r in view v
/// (model.ParagraphText): the text of the paragraph it renders (a settled
/// copy's in the final and original views), or, for a group an unsettled
/// render joins, the texts of its paragraphs one after the other. It also
/// returns the view texts of r.Parts when they make up that text, else
/// nil.
pub(crate) fn shown_text(r: &docx_view::Rendering, v: docx_model::View) -> (String, Vec<String>) {
    todo!()
}
