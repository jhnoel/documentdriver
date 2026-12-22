use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentReply is comment.reply (docxdriver's comment_reply).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentReply {
    #[tag(json = "at", doc = "The comment replied to (comment:N).")]
    pub at: CommentAddress,
    #[tag(json = "text", chars = "xml")]
    pub text: String,
}

impl Spec for CommentReply {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCommentReply is comment.reply's entry in the operation table.
// PORT: the Go variable opCommentReply (run_comment_reply.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_comment_reply() -> OpDef {
    todo!()
}

impl CommentReply {
    /// Run replies to a comment (comments.rs reply_comment_typed): the reply's
    /// records in all four comment parts, threaded under the parent's
    /// paragraph id, and its anchor where Word puts one: its range markers
    /// right after the parent's and its reference run right after the
    /// parent's, in whichever story the parent is anchored. A parent without
    /// a commentsExtended record gets one, so the reply's names it.
    /// docxdriver anchors only a parent whose three anchors are all in the
    /// body, and leaves the reply unanchored otherwise (W2). A parent with no
    /// reference run is refused; one without a paragraph id gets one.
    /// Comments are not tracked, so both change modes write the same.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
