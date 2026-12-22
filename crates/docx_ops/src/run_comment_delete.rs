use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentDelete is comment.delete (docxdriver's comment_delete).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentDelete {
    #[tag(json = "at", doc = "The comment (comment:N): it goes with every reply in its thread.")]
    pub at: CommentAddress,
}

impl Spec for CommentDelete {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCommentDelete is comment.delete's entry in the operation table.
// PORT: the Go variable opCommentDelete (run_comment_delete.go:9); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_comment_delete() -> OpDef {
    todo!()
}

impl CommentDelete {
    /// Run deletes a comment thread (comments.rs delete_comment_typed): the
    /// comment and every reply chained to it, from each comment part that
    /// exists, and their range markers and reference runs from every story
    /// (docxdriver strips the body's only). The runs an earlier comment.add
    /// of the plan split for a comment of the thread are put back as the
    /// input had them when nothing else changed their paragraph (unsplit).
    /// Comments are not tracked, so both change modes write the same.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
