use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// knownBookmark is one w:bookmarkStart of some story.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub(crate) struct KnownBookmark {
    pub(crate) name: String,
    pub(crate) id: String,
    pub(crate) part: String,
    pub(crate) start: Option<Node>,
}

impl Env {
    /// bookmarks returns every bookmark start of every story: the main
    /// document first, then the other stories (bookmarks.rs all_known).
    pub(crate) fn bookmarks(&self) -> std::result::Result<Vec<KnownBookmark>, gostd::Error> {
        todo!()
    }
}

/// levenshtein is the edit distance between a and b, in characters.
pub(crate) fn levenshtein(a: &str, b: &str) -> i64 {
    todo!()
}

/// closeNames are up to five names close to want, closest first; hidden
/// names only for a hidden query (bookmarks.rs close_matches).
pub(crate) fn close_names(known: &[KnownBookmark], want: &str) -> Vec<String> {
    todo!()
}

impl Env {
    /// findBookmark returns the bookmark named name: an exact match first, then
    /// one matching ignoring case (Word treats names case-insensitively),
    /// the main document before the other stories. No bookmark is not_found
    /// at at, with the close names.
    pub(crate) fn find_bookmark(&self, name: &str) -> std::result::Result<(KnownBookmark, Vec<KnownBookmark>), gostd::Error> {
        todo!()
    }
}

/// unusedName refuses name when another bookmark than except (nil: any)
/// uses it, ignoring case (bookmarks.rs ensure_unused).
pub(crate) fn unused_name(known: &[KnownBookmark], name: &str, field: &str, except: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Env {
    /// storyHandle opens a region over the story of part that holds n (the
    /// body, or the part's root).
    pub(crate) fn story_handle(&self, part: &str) -> std::result::Result<Rc<ooxml_edit::Handle>, gostd::Error> {
        todo!()
    }
}

/// removeBookmark removes the bookmark's start and every end with its id
/// in its part.
pub(crate) fn remove_bookmark(h: &ooxml_edit::Handle, b: &KnownBookmark) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// zeroWidth are the markers a bookmark marker may climb past without
/// changing the text it bookmarks.
pub(crate) static ZERO_WIDTH: &'static [&'static str] = &[
    "bookmarkStart",
    "bookmarkEnd",
    "commentRangeStart",
    "commentRangeEnd",
    "moveFromRangeStart",
    "moveFromRangeEnd",
    "moveToRangeStart",
    "moveToRangeEnd",
    "permStart",
    "permEnd",
    "proofErr",
];

/// textlessSibling is a sibling that occupies no text: properties and the
/// zero-width markers (bookmarks.rs is_textless).
pub(crate) fn textless_sibling(n: impl Into<Option<Node>>) -> bool {
    todo!()
}

/// siblingSide reports whether some sibling of n on one side carries
/// content: the nodes before n when start is set, the nodes after it
/// otherwise. A marker may sit beside n at this level only when the
/// whole side is properties and markers. It follows the tree's sibling
/// links: no slice of the parent's children is built.
pub(crate) fn sibling_side(n: Node, start: bool) -> bool {
    todo!()
}

/// markerAnchor is where a marker goes for unit n at a selection edge
/// (bookmarks.rs marker_anchor): n, or the outermost wrapper n begins
/// (start) or ends, below paragraph p. Markup-compatibility branches are
/// never entered: the marker goes beside the whole mc:AlternateContent.
pub(crate) fn marker_anchor(p: Node, n: Node, start: bool) -> Option<Node> {
    todo!()
}

impl Env {
    /// placeBookmark puts a bookmark's markers (w:id id, w:name name) in
    /// paragraph p of part, around the whole paragraph or the select span
    /// (bookmarks.rs place).
    pub(crate) fn place_bookmark(&self, part: &str, p: impl Into<Option<Node>>, pid: &str, id: &str, name: &str, sel: Option<&String>, occurrence: Option<&Whole>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
