use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentSetStatus is comment.set_status (docxdriver's comment_set_status).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentSetStatus {
    #[tag(json = "at", doc = "The comment (comment:N).")]
    pub at: CommentAddress,
    #[tag(json = "status")]
    pub status: CommentStatus,
}

impl Spec for CommentSetStatus {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCommentSetStatus is comment.set_status's entry in the operation table.
// PORT: the Go variable opCommentSetStatus (run_comment_set_status.go:16); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_comment_set_status() -> OpDef {
    todo!()
}

impl CommentSetStatus {
    /// Run resolves or reopens a comment (comments.rs resolve_comment_typed):
    /// w15:done on its commentsExtended record, written where it has none,
    /// and the commentsExtended part added where the document has none
    /// (docxdriver registers the comment parts and writes none of them, W1).
    /// A comment already so writes nothing; one without a paragraph id gets
    /// one.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
