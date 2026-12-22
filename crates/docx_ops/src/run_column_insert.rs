use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// InsertColumns is column.insert (docxdriver's edit_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct InsertColumns {
    #[tag(json = "at")]
    pub at: String,
    #[tag(json = "position")]
    pub position: InsertPosition,
    #[tag(json = "count")]
    pub count: Whole,
    #[tag(json = "as", default_ = "null")]
    pub alias: Option<String>,
}

impl Spec for InsertColumns {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opColumnInsert is column.insert's entry in the operation table.
// PORT: the Go variable opColumnInsert (run_column_insert.go:19); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_column_insert() -> OpDef {
    todo!()
}

impl Env {
    /// refuseTracked is the refusal of an operation Word records no revision
    /// for, in track mode.
    pub(crate) fn refuse_tracked(&self, op: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// gridColumn resolves a column address against a plain grid of width
/// columns: the 0-based column, and the grid's w:gridCol elements, which
/// must match the rows.
pub(crate) fn grid_column(t: &TableTarget, g: &TableGrid, width: i64) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

impl InsertColumns {
    /// Run inserts count columns before or after a grid column of a plain
    /// grid (table_structure.rs edit, insert_columns): each row gets empty
    /// cells like its cell in that column, and the grid copies of its
    /// w:gridCol. Direct only. With `as`, "$as/row:N/cell:M" names the new
    /// cells (M counting the new cells of row N).
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
