use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// commentState is a sheet's legacy comments as comment.add, comment.set
/// and comment.delete find them: the comments part (Part "" for none)
/// and its read, the cells with a threaded comment, and the legacy VML
/// drawing the sheet's legacyDrawing names (VMLPart "" for none).
#[derive(Clone)]
pub(crate) struct CommentState {
    pub(crate) s: Rc<xlsx_edit::Sheet>,
    /// RID, Part and XML are the comments relationship, part and text;
    /// List its read.
    pub rid: String,
    pub part: String,
    pub xml: String,
    pub list: xlsx_sheet::CommentsPart,
    /// Threaded holds each cell with a threaded comment.
    pub threaded: std::collections::BTreeMap<[i64; 2], bool>,
    /// Legacy is the sheet's legacyDrawing element ("" for none);
    /// VMLRID, VMLPart and VMLXML its relationship, part and text; VML
    /// its read and VMLErr why it cannot be read (nil when it can).
    pub legacy: String,
    pub vmlrid: String,
    pub vml_part: String,
    pub vmlxml: String,
    pub vml: xlsx_sheet::VML,
    pub vml_err: Option<gostd::Error>,
}

/// unreadableComments is the sheet's comments failing to read: the op's
/// target cannot be edited safely (unreadable_target at at, detail why).
pub(crate) fn unreadable_comments(s: &xlsx_edit::Sheet, detail: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// loadComments reads sheet s's comments. unreadable_target at at: the
/// sheet's relationships, its comments part (two comments relationships,
/// a missing or malformed part) or a threaded comments part cannot be
/// read, or its legacyDrawing names no VML drawing of the sheet. A VML
/// drawing that does not read is VMLErr, for the op that must edit it.
pub(crate) fn load_comments(env: &Env, s: &Rc<xlsx_edit::Sheet>) -> std::result::Result<CommentState, gostd::Error> {
    todo!()
}

/// partText is a small part's text; a part the package does not have is
/// an error.
pub(crate) fn part_text(env: &Env, part: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

gostd::sentinel! {
    /// errMissingPart is a relationship's target part that is not in the
    /// package.
    pub(crate) fn err_missing_part = "the part is missing"
}

/// legacyRID is the r:id of a legacyDrawing element (decoded), in the
/// scope of the sheet's root declarations; "" when it has none.
pub(crate) fn legacy_rid(s: &xlsx_edit::Sheet, legacy: &str) -> String {
    todo!()
}

impl CommentState {
    /// vmlUnreadable is the VML drawing an op must edit failing to read
    /// (unreadable_target at at).
    pub(crate) fn vml_unreadable(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// find returns the index of the comment on cell (row, col) of the
    /// comments part, or -1; two comments on the cell are unreadable_target.
    pub(crate) fn find(&self, row: i64, col: i64) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }

    /// refuseThreaded is operation_failed at at for a cell whose comment is
    /// threaded: the tool writes legacy comments (notes) only.
    pub(crate) fn refuse_threaded(&self, row: i64, col: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
