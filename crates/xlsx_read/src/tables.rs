use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Table is one table part (xl/tables/tableN.xml) of a worksheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Table {
    /// Name is table@displayName, the name formulas and table: addresses
    /// use (table@name when displayName is absent).
    pub name: String,
    /// Sheet is the name of the sheet holding it.
    pub sheet: String,
    /// Ref is table@ref, normalised (formula.ParseArea rules); a table
    /// whose ref does not parse is left out with a NotePart note.
    pub ref_: xlsx_formula::Range,
    /// HeaderRows is table@headerRowCount (default 1); TotalsRows is
    /// table@totalsRowCount (default 0). totalsRowShown does not count.
    pub header_rows: i64,
    pub totals_rows: i64,
    /// Columns are tableColumns/tableColumn@name in order.
    pub columns: Vec<String>,
}

/// parseTable reads a parsed table part of sheet. It fails when the
/// root is not <table> in a main namespace or its ref does not parse.
pub(crate) fn parse_table(doc: Document, sheet: &str) -> std::result::Result<Table, gostd::Error> {
    todo!()
}

impl Table {
    /// ColumnRange is the plain range of column col (matched ignoring case)
    /// for table:T/column:C: the column's cells in Ref without the header and
    /// totals rows. found is false when the table has no such column (the
    /// caller's not_found); hasData is false when no row is left (the caller
    /// refuses with invalid_operation: "table Sales has no data rows").
    pub fn column_range(&self, col: &str) -> (xlsx_formula::Range, bool, bool) {
        todo!()
    }
}

impl Book {
    /// Tables returns the tables of sheet sh, in the order of its
    /// relationships of type ctypes.RelTable, each parsed on first use and
    /// cached per sheet part. A table part that is missing or unreadable is
    /// left out with a NotePart note. It does not read the worksheet itself.
    pub fn tables(&self, sh: Option<&SheetInfo>) -> Vec<Table> {
        todo!()
    }

    /// Table finds a table by name on any worksheet, ignoring case; ok is
    /// false when there is none.
    pub fn table(&self, name: &str) -> Option<Table> {
        todo!()
    }
}
