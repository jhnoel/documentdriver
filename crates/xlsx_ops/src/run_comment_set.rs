use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentSet is comment.set.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentSet {
    #[tag(json = "at", doc = "The cell whose comment changes: Budget!B2.")]
    pub at: CellAddress,
    #[tag(json = "text", doc = "The comment's new text, as read --kind comments shows it.")]
    pub text: String,
}

impl Spec for CommentSet {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCommentSet is comment.set's entry in the operation table.
// PORT: the Go variable opCommentSet (run_comment_set.go:15); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_comment_set() -> OpDef {
    todo!()
}

impl CommentSet {
    /// Run replaces the text: not_found at at for a cell without a comment;
    /// operation_failed at at for a threaded one; unreadable_target as
    /// loadComments; invalid_operation at text past model.MaxText. A text
    /// equal to the comment's plain text (as read shows it) is a no-op,
    /// whatever runs store it. Otherwise the comment's <text> becomes one
    /// <t> (CommentsSetText); its other children and attributes stay.
    /// Changed: the cell, as a range unit.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
