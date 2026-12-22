use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// InsertRows is row.insert (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct InsertRows {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "position")]
    pub position: InsertPosition,
    #[tag(json = "count")]
    pub count: Whole,
    #[tag(json = "as", default_ = "null")]
    pub alias: Option<String>,
}

impl Spec for InsertRows {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRowInsert is row.insert's entry in the operation table.
// PORT: the Go variable opRowInsert (run_row_insert.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_row_insert() -> OpDef {
    todo!()
}

impl InsertRows {
    /// Run inserts count rows before or after a row of a plain grid
    /// (table_structure.rs edit, insert_rows): each new row has the row's
    /// properties and an empty cell like each of its cells. Tracked, each is a
    /// tracked row insertion (w:trPr/w:ins). With `as`, "$as/row:N" and
    /// "$as/row:N/cell:M" name the new rows and cells.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
