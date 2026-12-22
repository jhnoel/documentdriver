use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// BookmarkAdd is bookmark.add (docxdriver's bookmark_add).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct BookmarkAdd {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "name")]
    pub name: String,
    #[tag(json = "select", default_ = "null")]
    pub select: Option<String>,
    #[tag(json = "occurrence", default_ = "null")]
    pub occurrence: Option<Whole>,
}

impl Spec for BookmarkAdd {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opBookmarkAdd is bookmark.add's entry in the operation table.
// PORT: the Go variable opBookmarkAdd (run_bookmark_add.go:12); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_bookmark_add() -> OpDef {
    todo!()
}

impl BookmarkAdd {
    /// Run adds a bookmark around a paragraph or a span of its final view
    /// (bookmarks.rs add), in any story: a name no bookmark uses yet (ignoring
    /// case), the next bookmark id of the document, and markers beside the
    /// span's first and last run, outside every wrapper whose edge is the
    /// span's (the bookmarked text is the same either way).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
