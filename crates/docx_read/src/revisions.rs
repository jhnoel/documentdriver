use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// propChanges are the property-change record elements.
pub(crate) static PROP_CHANGES: &'static [&'static str] = &[
    "rPrChange",
    "pPrChange",
    "sectPrChange",
    "tblPrChange",
    "trPrChange",
    "tcPrChange",
    "tblGridChange",
    "numberingChange",
];

/// revisionKind is the kind name of a revision element by its local name,
/// and false for other elements.
pub(crate) fn revision_kind(n: impl Into<Option<Node>>) -> Option<String> {
    todo!()
}

/// revisionEntry is one listed revision: its attributes, its paragraph's
/// part-local index, locator and text, and (not printed) the revision
/// element and its paragraph (nil for a table row's).
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub(crate) struct RevisionEntry {
    pub(crate) id: String,
    pub(crate) kind: String,
    pub(crate) author: String,
    pub(crate) date: String,
    pub(crate) paragraph: i64,
    pub(crate) locator: String,
    pub(crate) text: String,
    pub(crate) node: Node,
    pub(crate) para: Node,
}

/// entryFor returns a revision entry from node n's revision attributes;
/// para is the paragraph holding n, nil for a row revision.
pub(crate) fn entry_for(n: impl Into<Option<Node>>, para: impl Into<Option<Node>>, kind: &str, paragraph: i64, locator: &str, text: &str) -> RevisionEntry {
    todo!()
}

/// collectRevisions lists the tracked changes of the story paragraphs
/// under container: content wrappers (with their all-view span and text),
/// paragraph-mark insertions and deletions, property changes, then table
/// row insertions and deletions.
pub(crate) fn collect_revisions(container: Node) -> Vec<RevisionEntry> {
    todo!()
}

/// listRevisions is the revisions read kind: the body's tracked changes,
/// then those of every header and footer part the sections use
/// (view.ChromePartNames, the order the markup and the revision address
/// resolver use), then those of the footnotes and endnotes read shows
/// (view.NotesShown), each with its part and, for a note's, the address
/// read shows it under (paragraph). Each is listed under the number read's
/// markup shows (ruling B46): its stored id, with "~k" for the kth entry
/// with that id. The notes are rendered only when a notes part holds a
/// revision element, so a document without note revisions lists exactly
/// what it listed before.
pub(crate) fn list_revisions(st: &Rc<docx_model::Document>, opt: &Options) -> std::result::Result<std::collections::BTreeMap<String, Rc<dyn std::any::Any>>, gostd::Error> {
    todo!()
}

/// noteRevisionLocation returns the address read shows a note paragraph
/// under (ruling B38): its own address when it has one (ids, from
/// view.StoryParagraphs), else that of the body paragraph holding the
/// first reference to the note holding rev (refs,
/// noteReferenceParagraphs), "" when neither exists.
pub(crate) fn note_revision_location(ids: &std::collections::HashMap<Node, String>, refs: &std::collections::BTreeMap<String, String>, rev: Node, paragraph: impl Into<Option<Node>>) -> String {
    todo!()
}

/// noteReferenceParagraphs maps each note a body reference names ("footnote"
/// or "endnote", a NUL and the note id) to the address of the body
/// paragraph holding its first reference in document order, in one walk
/// of the main document.
pub(crate) fn note_reference_paragraphs(st: &docx_model::Document) -> std::collections::BTreeMap<String, String> {
    todo!()
}

/// notesHaveRevisions reports whether the footnotes or endnotes part
/// holds a revision element (revisionKind), without rendering.
pub(crate) fn notes_have_revisions(pkg: &docx_model::Package) -> bool {
    todo!()
}
