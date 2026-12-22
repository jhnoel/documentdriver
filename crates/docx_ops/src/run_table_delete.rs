use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DeleteTable is table.delete (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct DeleteTable {
    #[tag(json = "at")]
    pub at: String,
}

impl Spec for DeleteTable {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTableDelete is table.delete's entry in the operation table.
// PORT: the Go variable opTableDelete (run_table_delete.go:18); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_table_delete() -> OpDef {
    todo!()
}

impl DeleteTable {
    /// Run deletes a table (table_structure.rs edit, delete). Tracked, every
    /// row is a tracked row deletion with its content deleted, as Word records
    /// a deleted table, and rows the author inserted go outright (the table
    /// with the last of them); direct, the table is removed. A cell or text
    /// box the table leaves without a closing paragraph gets an empty one. A
    /// table without rows is refused in both modes: it has nothing a tracked
    /// deletion could mark (docxdriver removes it untracked).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// closeStory gives a cell or text box that a removed table left without
/// a closing paragraph (a story other than the body must end with one) an
/// empty paragraph.
pub(crate) fn close_story(env: &Env, h: &Rc<ooxml_edit::Handle>, c: impl Into<Option<Node>>, tracked: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// lastBlock returns c's last paragraph or table child, or nil.
pub(crate) fn last_block(c: Node) -> Option<Node> {
    todo!()
}
