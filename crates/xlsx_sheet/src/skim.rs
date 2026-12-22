use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Scanner<'_> {
    /// skim finishes a SkimAfterBand scan that the tokenizer left at the
    /// first row after the band (s.skimAt): it lexes the rest of sheetData
    /// for the cells that widen the used range, by the rules startRow,
    /// startCell and endCell apply, then tokenizes the root's start tag and
    /// everything after sheetData's end tag for the units. again is true
    /// when a tag in the lexed rows declares a namespace, which the lexer
    /// does not resolve: the caller scans the whole part again.
    pub(crate) fn skim(&mut self, src: &str) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// skimRows lexes sheetData from s.skimAt to its end tag, adding each
    /// cell that holds a value, an inline string or a formula to the used
    /// range, and returns the offset just past sheetData's end tag. A row or
    /// cell the tokenized pass would skip is skipped (its order, grid and
    /// address rules), as is every element not in the main namespace.
    pub(crate) fn skim_rows(&self, src: &str) -> std::result::Result<(i64, bool), gostd::Error> {
        todo!()
    }

    /// skimClose ends the element at depth inside sheetData for skimRows: a
    /// cell that held a value, an inline string or a formula widens the
    /// used range, as endCell does.
    pub(crate) fn skim_close(&self, depth: i64, row_ok: bool, cell_ok: &mut bool, cell_has: bool, row: i64, col: i64) {
        todo!()
    }

    /// lexMain reports whether the lexed start tag t is the main-namespace
    /// element local, its prefix resolved in the scope the tokenized pass
    /// left (a tag that declares a namespace never reaches here).
    pub(crate) fn lex_main(&self, src: &str, t: ooxml_xmlscan::Token, local: &str) -> bool {
        todo!()
    }
}

/// skimRow returns the number of the lexed row tag t after the row
/// lastRow, and false when startRow would skip it (r that does not parse
/// or is off the grid, or a number not after lastRow).
pub(crate) fn skim_row(src: &str, t: ooxml_xmlscan::Token, last_row: i64) -> Option<i64> {
    todo!()
}

/// skimCell returns the column of the lexed cell tag t in row after
/// column lastCol, and false when startCell would skip it (r that does
/// not parse or names another row, a column off the grid or not after
/// lastCol).
pub(crate) fn skim_cell(src: &str, t: ooxml_xmlscan::Token, row: i64, last_col: i64) -> Option<i64> {
    todo!()
}
