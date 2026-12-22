use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DefaultColumnWidth is the width of a new table's grid columns, in
/// twips (docxdriver's 2400, 1.67 inches), written in the form of the
/// part's conformance class (model.NewTwips: 120pt in a Strict part).
pub const DEFAULT_COLUMN_WIDTH: i64 = 2400;

/// MaxTableSize bounds a new table's rows and columns (the plan rule).
pub const MAX_TABLE_SIZE: i64 = 100;

gostd::sentinel! {
    /// ErrTableSize is a table shape outside 1..MaxTableSize.
    pub fn err_table_size = "build: a new table has 1 to 100 rows and columns"
}

/// NewTable returns a detached new table of rows x columns empty cells,
/// parsed for placement under element at (a body or a cell), and its cell
/// paragraphs in row-major order. The caller places it (Handle.PlaceAt)
/// and fills the paragraphs.
pub fn new_table(h: &ooxml_edit::Handle, at: impl Into<Option<Node>>, rows: i64, columns: i64) -> std::result::Result<(Node, Vec<Node>), gostd::Error> {
    todo!()
}
