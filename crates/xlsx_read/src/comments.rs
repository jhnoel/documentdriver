use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentsResult is `xlsx read <file> --kind comments`: every comment
/// of the workbook's worksheets (or of --sheet's), in tab order and, per
/// sheet, in the comments part's order, then the threaded comments no
/// legacy comment stands for.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct CommentsResult {
    #[tag(json = "base")]
    pub base: String,
    #[tag(json = "comments")]
    pub comments: Vec<CommentEntry>,
    #[tag(json = "notes")]
    pub notes: Vec<xlsx_model::Note>,
}

/// CommentEntry is one comment, in the form comment.add takes back: at,
/// text, author.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct CommentEntry {
    /// At is the cell, sheet-qualified ("Budget!B2").
    #[tag(json = "at")]
    pub at: String,
    /// Author is the comment's author as the authors list stores it (a
    /// threaded comment's: its person's displayName); left out when the
    /// comment's authorId (personId) names none, with a note.
    #[tag(json = "author,omitempty")]
    pub author: String,
    /// Text is the comment's plain text: its runs joined, formatting
    /// left out (a threaded comment's: its first comment's text).
    #[tag(json = "text")]
    pub text: String,
    /// Threaded is true for a threaded comment (Excel 365's comments,
    /// which the tool does not write); Replies are its replies, in order.
    #[tag(json = "threaded,omitempty")]
    pub threaded: bool,
    #[tag(json = "replies,omitempty")]
    pub replies: Vec<ReplyEntry>,
}

/// ReplyEntry is one reply of a threaded comment.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::ToJson)]
pub struct ReplyEntry {
    #[tag(json = "author,omitempty")]
    pub author: String,
    #[tag(json = "text")]
    pub text: String,
}

/// Comments is `xlsx read <file> --kind comments [--sheet sheet:Name]`.
///
///   - Every worksheet (or the one sheetName names, ignoring case; an
///     unknown one is not_found at --sheet) in tab order: its comments
///     relationship's part (sheet.ReadComments), each comment whose ref
///     is one cell (others are left out with a NoteComment note), its
///     author from authorId (left out with a note when out of range).
///   - Threaded comments (the sheet's relationships whose type ends in
///     /threadedComment, sheet.ReadThreaded; authors from the workbook's
///     persons part): a legacy comment on a cell with a threaded
///     comment is shown as the thread (threaded, the first comment's text
///     and author, replies); a thread with no legacy comment is listed
///     after the sheet's comments.
///   - A part that is missing or cannot be read is left out with a
///     NotePart note at it (contract section 10).
///
/// Errors: openBook's invalid_document cases and a safety-limit trip.
pub fn comments(input: &[u8], sheet_name: &str, opt: &Options) -> std::result::Result<CommentsResult, gostd::Error> {
    todo!()
}

/// smallPart is a small part's name and text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct SmallPart {
    pub(crate) name: String,
    pub(crate) text: String,
}

impl Book {
    /// smallText returns the text of relationship r's target part; false,
    /// with a NotePart note, when it is missing or cannot be read.
    pub(crate) fn small_text(&self, rels: &opc::Rels, r: &opc::Relationship) -> Option<SmallPart> {
        todo!()
    }
}

/// threadMap is a sheet's threads by cell (each the thread's comments,
/// the first comment then its replies, in document order), with the
/// cells in the order their first comments come.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct ThreadMap {
    pub(crate) by: std::collections::BTreeMap<[i64; 2], Vec<xlsx_sheet::ThreadedComment>>,
    pub(crate) order: Vec<[i64; 2]>,
}

impl Book {
    /// threads reads the sheet's threaded comments parts; the bool is
    /// whether it has one that reads.
    pub(crate) fn threads(&self, rels: &opc::Rels) -> Option<ThreadMap> {
        todo!()
    }

    /// threadEntry is the entry of the thread list on cell at: the first
    /// comment without a parentId (else the first), its text and author,
    /// and the others as replies.
    pub(crate) fn thread_entry(&self, at: &str, list: &[xlsx_sheet::ThreadedComment], persons: &std::collections::BTreeMap<String, String>) -> CommentEntry {
        todo!()
    }

    /// persons reads the workbook's persons part (its relationship whose
    /// type is ctypes.RelPerson): person ids to display names; nil, with a
    /// note, when it is missing or cannot be read.
    pub(crate) fn persons(&self) -> std::collections::BTreeMap<String, String> {
        todo!()
    }
}
