use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The note parts read shows notes from, at docxdriver's fixed names (as
/// the view's).
pub(crate) const FOOTNOTES_PART: &str = "word/footnotes.xml";

pub(crate) const ENDNOTES_PART: &str = "word/endnotes.xml";

/// storyParagraph is a paragraph of a story other than the body that
/// read shows, with the name of its story (header, footer, footnote,
/// endnote).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct StoryParagraph {
    pub(crate) node: Node,
    pub(crate) story: String,
}

/// storyEntries returns the find entries of the paragraphs of the other
/// stories read shows, after the body's: those of the headers and footers
/// the sections name (in section order, headers default, first, even, then
/// footers, each part once), then those of the regular footnotes and then
/// endnotes whose references the view shows, each in the order first
/// referenced. An entry is paragraphEntry's with the story's name; its
/// id is the address the text operations resolve it by (view's
/// StoryParagraphs, given in ids), absent when it has none. match gives each
/// paragraph's text as read shows it and whether to list it. main is
/// the main document read renders the view from (the settled copy in the
/// final and original views, view.Visibility.Settled): its sections name
/// the headers and footers and its references the notes.
pub(crate) fn story_entries(st: &docx_model::Document, main: &docx_model::XML, ids: &std::collections::HashMap<Node, String>, v: docx_model::View, opt: &Options, match_: &mut dyn FnMut(Node) -> Option<String>) -> std::result::Result<Vec<std::collections::BTreeMap<String, Rc<dyn std::any::Any>>>, gostd::Error> {
    todo!()
}

/// shownStoryParagraphs lists the paragraphs of the headers, footers and
/// notes read shows in view v, in storyEntries' order, as main's sections
/// and references name them.
pub(crate) fn shown_story_paragraphs(st: &docx_model::Document, main: &docx_model::XML, v: docx_model::View) -> Vec<StoryParagraph> {
    todo!()
}

/// regularNotes returns the regular notes (w:footnote or w:endnote, named
/// by tag, without a w:type) of the notes part by id; of several sharing
/// an id the last, as read shows it.
pub(crate) fn regular_notes(pkg: &docx_model::Package, part: &str, tag: &str) -> std::collections::BTreeMap<String, Node> {
    todo!()
}

/// referencedNotes returns the ids of the note references (w:footnoteReference
/// or w:endnoteReference, named by ref) under roots that view v shows, each
/// once, in the order first referenced: the final view leaves out a
/// reference inside a tracked deletion, the original view one inside a
/// tracked insertion.
pub(crate) fn referenced_notes(roots: &[Node], ref_: &str, v: docx_model::View) -> Vec<String> {
    todo!()
}
