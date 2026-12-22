use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// storyRelationships are the relationship types (by their last path
/// segment) of the stories besides the body, in listing order.
pub(crate) static STORY_RELATIONSHIPS: &'static [&'static str] = &["header", "footer", "footnotes", "endnotes", "comments"];

/// bookmarkTextLimit caps the characters of bookmarked text listed.
pub(crate) const BOOKMARK_TEXT_LIMIT: i64 = 200;

/// storyParts returns the other story parts the main document relates to,
/// in relationship-type order, then relationship order: headers, footers,
/// footnotes, endnotes and comments. Targets are joined to the document's
/// directory as written.
pub(crate) fn story_parts(pkg: &docx_model::Package) -> Vec<String> {
    todo!()
}

#[derive(Clone, Debug, Default, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) struct BookmarkEntry {
    pub(crate) name: String,
    pub(crate) id: String,
    pub(crate) part: String,
    pub(crate) start: RefCell<Option<String>>,
    pub(crate) end: RefCell<Option<String>>,
    pub(crate) start_pending: Cell<bool>,
    pub(crate) text: RefCell<String>,
    pub(crate) chars: Cell<i64>,
    pub(crate) truncated: Cell<bool>,
}

impl BookmarkEntry {
    /// push appends s to the entry text until the character limit.
    pub(crate) fn push(&self, s: &str) {
        todo!()
    }
}

#[derive(Clone)]
pub(crate) struct BookmarkWalk {
    pub(crate) part: String,
    pub(crate) para_id: Rc<dyn Fn(Node) -> String>,
    pub(crate) entries: Vec<Rc<BookmarkEntry>>,
    pub(crate) open: Vec<i64>,
    pub(crate) last_para: Option<String>,
}

impl BookmarkWalk {
    /// node walks children of n; para is the enclosing paragraph's id when
    /// inside one (inPara). Inside a paragraph the text of each element is
    /// the one the paragraph's final view shows (model.ShownAs, as
    /// model.ParagraphText counts it: B89), inRun saying whether n is a run
    /// and inDel whether it is inside a deletion. It recurses only over a tree
    /// the tokenizer built.
    pub(crate) fn node(&mut self, n: Node, para: Option<&String>, in_para: bool, in_run: bool, in_del: bool) {
        todo!()
    }
}

/// walkStory returns one story's bookmark entries in document order.
pub(crate) fn walk_story(x: &docx_model::XML, part: &str, para_id: Rc<dyn Fn(Node) -> String>) -> Vec<Rc<BookmarkEntry>> {
    todo!()
}

/// listBookmarks is the bookmarks read kind: every bookmark of every story
/// with its name, w:id, whether it is hidden, its start and end paragraph
/// ids, its current-view text (at most 200 characters, then "…") and part.
/// Body paragraphs have their resolved addresses; other stories' paragraphs
/// their w14:paraId as written, uppercased.
pub(crate) fn list_bookmarks(d: &docx_model::Document) -> std::collections::BTreeMap<String, Rc<dyn std::any::Any>> {
    todo!()
}

/// optString returns an optional string as a JSON value, or nil.
pub(crate) fn opt_string(s: Option<&String>) -> Option<Rc<dyn std::any::Any>> {
    todo!()
}

/// rustUpper uppercases s as Rust's str::to_uppercase does for the
/// characters whose uppercase is longer than one character and that a
/// paragraph id could plausibly hold (ß and the Latin ligatures); every
/// other character takes its simple uppercase mapping.
pub(crate) fn rust_upper(s: &str) -> String {
    todo!()
}
