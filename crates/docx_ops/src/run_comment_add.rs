use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentAdd is comment.add (docxdriver's comment_add).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentAdd {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "select", default_ = "null")]
    pub select: Option<String>,
    #[tag(json = "occurrence", default_ = "null")]
    pub occurrence: Option<Whole>,
    #[tag(json = "text", chars = "xml")]
    pub text: String,
}

impl Spec for CommentAdd {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCommentAdd is comment.add's entry in the operation table.
// PORT: the Go variable opCommentAdd (run_comment_add.go:27); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_comment_add() -> OpDef {
    todo!()
}

/// initials are a comment author's initials (comments.rs
/// initials_from_author): the first ASCII letter of each of the first four
/// words that have one, upper-cased.
pub(crate) fn initials(author: &str) -> String {
    todo!()
}

impl Env {
    /// commentParts returns the comment parts after checking, before any
    /// change, that the operation can write them: every existing one parses,
    /// and a missing one can be registered (unreadable_target otherwise).
    pub(crate) fn comment_parts(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

impl CommentAdd {
    /// anchor returns the span the comment covers (typed.rs comment_add_typed):
    /// one match of select in the paragraph's final view (with occurrence),
    /// or the whole paragraph, deleted text included, when there is none.
    pub(crate) fn anchor(&self, p: Node, id: &str) -> std::result::Result<docx_span::Span, gostd::Error> {
        todo!()
    }

    /// Run anchors a new comment (typed.rs comment_add_typed, comments.rs
    /// anchor_comment_at): w:commentRangeStart before the span's first
    /// element, w:commentRangeEnd after its last, and the reference run
    /// after the range end, outside any wrapper the end sits in; the
    /// comment's records go to all four comment parts (docx edit's
    /// AddCommentRecords), with ids from the workspace's allocator. The span
    /// comes from the span engine (span.Isolate); a selection that crosses a
    /// comment, field, drawing, note or content control is refused. Comments
    /// are not tracked, so both change modes write the same. When the span
    /// splits runs of a paragraph the plan has not changed, the split is
    /// recorded, so that deleting the comment again restores the input's
    /// runs (comment_unsplit.go).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// placeAnchor puts comment cid's range markers at the edges of units
/// (an isolated span of paragraph p; none for an empty paragraph, whose
/// markers go at its end), beside the first and last unit wherever they
/// stand, inside hyperlinks and revision wrappers too, and its reference
/// run after the range end at the paragraph's level: a reference inside a
/// hyperlink or a revision wrapper would be linked or revised with it.
pub(crate) fn place_anchor(h: &ooxml_edit::Handle, p: impl Into<Option<Node>>, units: &[Node], cid: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
