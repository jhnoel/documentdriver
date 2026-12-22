use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// storyRels are the relationship types of the main document's other
/// stories, in the order their paragraphs are counted (the edit layer's
/// StoryParts).
pub(crate) static STORY_RELS: &'static [&'static str] = &[
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/header",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footer",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/footnotes",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/endnotes",
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/comments",
];

impl Renderer {
    /// storyParaIDs gives the paragraphs of the main document's other stories
    /// (headers, footers, footnotes, endnotes, comments) the addresses the
    /// text and bookmark operations resolve them by: the stored w14:paraId in
    /// upper case, "~n" for the n-th paragraph of those stories sharing it
    /// (counted across the parts in storyRels order, each in document order).
    /// A paragraph whose address a body paragraph holds has none here: the
    /// body paragraph wins. A paragraph without a stored id has no address.
    /// Ord is -1: the markup gives such a paragraph no data-ord.
    pub(crate) fn story_para_ids(&self, body: &std::collections::HashMap<Node, docx_model::ParaID>) -> std::collections::HashMap<Node, docx_model::ParaID> {
        todo!()
    }
}

/// StoryParagraph is a paragraph of one of the main document's other
/// stories with its address (storyParaIDs) and its part.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct StoryParagraph {
    pub node: Node,
    pub id: String,
    pub part: String,
    /// Comment is set for a paragraph of the comments part.
    pub comment: bool,
}

/// StoryParagraphs lists the addressed paragraphs of d's other stories
/// (headers, footers, footnotes, endnotes, comments), in the order their
/// addresses are counted.
pub fn story_paragraphs(d: &Rc<docx_model::Document>) -> Vec<StoryParagraph> {
    todo!()
}

impl Renderer {
    /// storyParagraphs lists addressed paragraphs of other stories excluding body addresses.
    pub(crate) fn story_paragraphs(&self, body: &std::collections::HashMap<Node, docx_model::ParaID>) -> Vec<StoryParagraph> {
        todo!()
    }
}
