use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// comment.add's rules. An author is a non-empty text without control
/// characters (linkText). A comment's text is any text of at most
/// model.MaxText UTF-16 units (Excel's limit on a cell's text; checked
/// when the op runs, checkCommentText, so that help does not print a
/// 32,768-character example); characters XML cannot carry are stored with
/// the _xHHHH_ escape.
// PORT: the Go variable addCommentRules (rules_comments.go:16); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn add_comment_rules() -> Vec<Rule> {
    todo!()
}

/// checkCommentText refuses a text longer than model.MaxText UTF-16
/// units: invalid_operation at text.
pub(crate) fn check_comment_text(s: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
