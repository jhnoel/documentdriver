use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// BookmarkMove is bookmark.move (docxdriver's bookmark_move).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct BookmarkMove {
    #[tag(json = "at")]
    pub at: BookmarkAddress,
    #[tag(json = "to", doc = "The paragraph the bookmark moves to.")]
    pub to: ParagraphAddress,
    #[tag(json = "select", default_ = "null")]
    pub select: Option<String>,
    #[tag(json = "occurrence", default_ = "null")]
    pub occurrence: Option<Whole>,
}

impl Spec for BookmarkMove {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opBookmarkMove is bookmark.move's entry in the operation table.
// PORT: the Go variable opBookmarkMove (run_bookmark_move.go:16); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_bookmark_move() -> OpDef {
    todo!()
}

impl BookmarkMove {
    /// Run moves a bookmark to a paragraph or a span of one, in any story
    /// (bookmarks.rs move_to): its markers are removed and placed anew with its
    /// id and name, as bookmark.add places them.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
