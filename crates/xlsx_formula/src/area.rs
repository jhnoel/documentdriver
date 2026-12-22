use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ParseArea parses an A1 cell or area such as "B2:D10" or "c5:a1" (no
/// whole rows or columns; spaces around it are trimmed) and normalises
/// it: From top-left, To bottom-right, no "$" flags, Single when it is
/// one cell (A1:A1 included). It reports false for anything ParseRange
/// refuses and for row or column ranges.
pub fn parse_area(s: &str) -> Option<Range> {
    todo!()
}

impl Range {
    /// Normalized returns r without "$" flags, From at the top-left and To at
    /// the bottom-right (for whole rows, the lower row first; for whole
    /// columns, the left one). A Single cell is returned as it is, flags
    /// cleared; Single is never set or cleared.
    pub fn normalized(self) -> Range {
        todo!()
    }
}

/// AppendColumnName appends the letters of 1-based column n to b (1 is
/// A, 16384 is XFD) and returns the extended slice; nothing for n below
/// 1. It does not allocate beyond b's growth. ColumnName is its string
/// form.
pub fn append_column_name(b: &[u8], n: i64) -> Vec<u8> {
    todo!()
}

/// QuoteSheet returns sheet name as a reference prefix writes it, without
/// the "!": bare when NeedsQuote is false, else in single quotes with each
/// quote doubled: "Q1 Budget" becomes 'Q1 Budget', and a name holding a
/// quote gets it twice inside the quotes.
pub fn quote_sheet(name: &str) -> String {
    todo!()
}
