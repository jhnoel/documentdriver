use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// BookmarkRename is bookmark.rename (docxdriver's bookmark_rename).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct BookmarkRename {
    #[tag(json = "at")]
    pub at: BookmarkAddress,
    #[tag(json = "name", doc = "The new name.")]
    pub name: String,
}

impl Spec for BookmarkRename {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opBookmarkRename is bookmark.rename's entry in the operation table.
// PORT: the Go variable opBookmarkRename (run_bookmark_rename.go:10); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_bookmark_rename() -> OpDef {
    todo!()
}

impl BookmarkRename {
    /// Run renames a bookmark of any story (bookmarks.rs rename): the new name
    /// may be the old one in another case, but no other bookmark's. Renaming
    /// to the name it has writes nothing.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
