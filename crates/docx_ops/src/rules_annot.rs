use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// bookmarkNameRule is docxdriver's bookmark name rule as its messages
/// state it.
pub(crate) const BOOKMARK_NAME_RULE: &str = "a bookmark name starts with a letter, continues with letters, digits or underscores, and has at most 40 characters (for example \"Clause_4_2\")";

/// alphabetic is Rust's char::is_alphabetic (the Alphabetic property).
pub(crate) fn alphabetic(r: char) -> bool {
    todo!()
}

/// newBookmarkName is bookmarks::validate_new_name: the message for a name
/// an operation would create, or "".
pub(crate) fn new_bookmark_name(name: &str, field: &str) -> String {
    todo!()
}

pub(crate) const EXISTING_BOOKMARK_MSG: &str = "at must name an existing bookmark as bookmark:Name; read --kind bookmarks lists them";

/// newNameRule returns the rule checking a new bookmark name field.
pub(crate) fn new_name_rule<T: Clone + 'static>(field: &str, name: impl Fn(&T) -> String + 'static, example: &str) -> Rule {
    todo!()
}

/// existingNameRule returns the rule checking an existing bookmark address.
pub(crate) fn existing_name_rule<T: Clone + 'static>(at: impl Fn(&T) -> BookmarkAddress + 'static, example: &str) -> Rule {
    todo!()
}

/// selectRules is validate_bookmark_select.
pub(crate) fn select_rules<T: Clone + 'static>(sel: impl Fn(&T) -> (String, Whole) + 'static, op: &str, head: &str) -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable bookmarkAddRules (rules_annot.go:85); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn bookmark_add_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable bookmarkMoveRules (rules_annot.go:91); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn bookmark_move_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable bookmarkRenameRules (rules_annot.go:97); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn bookmark_rename_rules() -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable bookmarkDeleteRules (rules_annot.go:104); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn bookmark_delete_rules() -> Vec<Rule> {
    todo!()
}

pub(crate) const COMMENT_TEXT_MSG: &str = "comment text must be non-empty";

// PORT: the Go variable commentAddRules (rules_annot.go:111); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn comment_add_rules() -> Vec<Rule> {
    todo!()
}

/// commented is an op that names an existing comment.
pub(crate) trait Commented {
}

impl<T: Commented> Commented for Rc<T> {
}

/// commentAtOf returns comment specs' address, or empty for others.
pub(crate) fn comment_at_of(s: &dyn std::any::Any) -> CommentAddress {
    todo!()
}

/// commentAtRules returns the rule checking a comment address field.
pub(crate) fn comment_at_rules<T: Clone + 'static + Commented>(example: &str) -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable commentReplyRules (rules_annot.go:147); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn comment_reply_rules() -> Vec<Rule> {
    todo!()
}

/// revisionRules are the checks of revision.accept and revision.reject,
/// whose selection is revision.convert_to_formatting's: one revision, all
/// of them or the revisions of some paragraphs, the last two narrowed to
/// one author's by author.
pub(crate) fn revision_rules<T: Clone + 'static>(get: impl Fn(&T) -> (Option<RevisionScope>, bool, Option<RevisionAuthor>) + 'static, op: &str) -> Vec<Rule> {
    todo!()
}

// PORT: the Go variable convertRules (rules_annot.go:178); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn convert_rules() -> Vec<Rule> {
    todo!()
}
