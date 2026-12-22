use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// InsertTable is table.insert (docxdriver's insert_table).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct InsertTable {
    #[tag(json = "at")]
    pub at: ParagraphAddress,
    #[tag(json = "position")]
    pub position: InsertPosition,
    #[tag(json = "rows")]
    pub rows: Whole,
    #[tag(json = "columns")]
    pub columns: Whole,
    #[tag(json = "cells", default_ = "null", chars = "xml")]
    pub cells: Option<Vec<Vec<String>>>,
    #[tag(json = "as", default_ = "null")]
    pub alias: Option<String>,
}

impl Spec for InsertTable {
    fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTableInsert is table.insert's entry in the operation table.
// PORT: the Go variable opTableInsert (run_table_insert.go:25); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_table_insert() -> OpDef {
    todo!()
}

impl InsertTable {
    /// Run inserts a rows x columns table before or after a paragraph of the
    /// body or of a table cell (table_structure.rs insert), its cells filled
    /// row by row with the inline content of cells (the build lowering,
    /// build.NewTable and build.Inline). Every cell paragraph gets its id at
    /// once, so later operations address it; with `as`, "$as" names the table
    /// (and "$as/row:N/cell:M" its cells) and "$as_rNcM" the paragraph of row N
    /// column M. Tracked, every row is a row insertion and every cell's
    /// content an insertion, as Word writes an inserted table. A table that
    /// would end a cell needs a paragraph after it: direct mode adds one;
    /// track mode refuses, since rejecting could not take it away. A
    /// section-break paragraph is refused as the anchor.
    pub fn run(&mut self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// cellField is the plan path of one cell's html.
pub(crate) fn cell_field(r: i64, c: i64) -> String {
    todo!()
}
