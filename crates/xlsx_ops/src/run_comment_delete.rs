use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentDelete is comment.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentDelete {
    #[tag(json = "at", doc = "The cell whose comment goes: Budget!B2.")]
    pub at: CellAddress,
}

impl Spec for CommentDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCommentDelete is comment.delete's entry in the operation table.
// PORT: the Go variable opCommentDelete (run_comment_delete.go:14); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_comment_delete() -> OpDef {
    todo!()
}

impl CommentDelete {
    /// Run deletes the comment: not_found at at for a cell without one;
    /// operation_failed at at for a threaded one; unreadable_target as
    /// loadComments, and for a VML drawing that does not read (ReadVML).
    ///
    ///   - The comment element goes; so does the last author when only it
    ///     named that author (AuthorUnused: no authorId shifts). The last
    ///     comment takes the comments part and its relationship.
    ///   - Every note shape on the cell goes from the VML drawing the
    ///     sheet's legacyDrawing names. A drawing left with no shape (other
    ///     than the shape layout and types) goes with its relationship and
    ///     the legacyDrawing element.
    ///   - Changed: the cell, as a range unit.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// dropNoteShapes removes every note shape on cell (row, col) from the
/// sheet's VML drawing, and the drawing when no shape is left.
pub(crate) fn drop_note_shapes(env: &Env, st: &CommentState, row: i64, col: i64) -> std::result::Result<(), gostd::Error> {
    todo!()
}
