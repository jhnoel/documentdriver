use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// BookmarkDelete is bookmark.delete (docxdriver's bookmark_delete).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct BookmarkDelete {
    #[tag(json = "at")]
    pub at: BookmarkAddress,
}

impl Spec for BookmarkDelete {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opBookmarkDelete is bookmark.delete's entry in the operation table.
// PORT: the Go variable opBookmarkDelete (run_bookmark_delete.go:9); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_bookmark_delete() -> OpDef {
    todo!()
}

impl BookmarkDelete {
    /// Run removes a bookmark of any story, its start and every end with its
    /// id (bookmarks.rs delete); the text is unchanged.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
