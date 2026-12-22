use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Table is a table part's facts (a ListObject).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Table {
    /// Name is table@displayName, the name formulas and table: addresses
    /// use; table@name when displayName is absent.
    pub name: String,
    /// Ref is table@ref, normalised: From top-left, To bottom-right, no
    /// "$" flags, Single for one cell (header and totals rows included).
    pub ref_: xlsx_formula::Range,
    /// HeaderRows is table@headerRowCount (default 1); TotalsRows
    /// table@totalsRowCount (default 0). A value that is not ParseIndex
    /// keeps the default. totalsRowShown does not count.
    pub header_rows: i64,
    pub totals_rows: i64,
    /// Columns are tableColumns/tableColumn@name in order (never nil).
    pub columns: Vec<String>,
}

/// ParseTable reads the root of a parsed table part. It fails when root
/// is not <table> in a main namespace or its ref is not an A1 cell or
/// area.
pub fn parse_table(root: impl Into<Option<Node>>) -> std::result::Result<Table, gostd::Error> {
    todo!()
}
