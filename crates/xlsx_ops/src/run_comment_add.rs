use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CommentAdd is comment.add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CommentAdd {
    #[tag(json = "at", doc = "The cell the comment is on: Budget!B2.")]
    pub at: CellAddress,
    #[tag(json = "text", doc = "The comment's text, as read --kind comments shows it; new lines are kept.")]
    pub text: String,
    #[tag(json = "author", doc = "The name the comment is by, as read --kind comments shows it.")]
    pub author: String,
}

impl Spec for CommentAdd {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opCommentAdd is comment.add's entry in the operation table.
// PORT: the Go variable opCommentAdd (run_comment_add.go:18); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_comment_add() -> OpDef {
    todo!()
}

impl CommentAdd {
    /// Run adds the comment:
    ///
    ///   - not_found, unreadable_target: the sheet, its comments
    ///     (loadComments) or, when it must change, its VML drawing (path at);
    ///     invalid_operation at text past model.MaxText.
    ///   - operation_failed at at: the cell has a comment (threaded or not),
    ///     or a note shape without one; a Strict workbook without a comments
    ///     part or VML drawing for the sheet; a VML drawing with no free
    ///     shape id or without the VML prefixes on its root.
    ///   - The comments part gets a <comment ref authorId> in row-major
    ///     order with one <t> (CommentElement), and the author (matched
    ///     exactly) is appended to its authors when it is new; a sheet
    ///     without one gets a new part (NewComments, edit.AddCommentsPart).
    ///   - The VML drawing the sheet's legacyDrawing names gets a hidden
    ///     note shape for the cell (VMLAddNote), every other shape kept
    ///     (form controls); a sheet without one gets a new drawing
    ///     (NewVML, edit.AddVMLPart, its id block one past every block the
    ///     package's VML drawings use) and a legacyDrawing element.
    ///   - Changed: the cell, as a range unit.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// addToComments puts the comment into the sheet's comments part,
/// appending its author when the part does not list it.
pub(crate) fn add_to_comments(env: &Env, st: &CommentState, ref_: &str, o: &CommentAdd) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// nextIDBlock is the o:idmap block of a new VML drawing: one past the
/// largest block any VML drawing of the package uses (1 when none). A
/// drawing whose blocks cannot be read is unreadable_target at at (a
/// shape id the new drawing gave could clash with one of its own).
pub(crate) fn next_id_block(env: &Env) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// legacyElement returns a <legacyDrawing r:id=rid/> in prefix p, with
/// the relationships prefix root (the worksheet's start tag) binds, or
/// declaring one when it binds none.
pub(crate) fn legacy_element(p: &str, root: &str, rid: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}
