use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ColRun is one <col> of a <cols> element: its whole element span
/// cols[Start:End], its start tag, its min and max values and their
/// attributes (for spans to rewrite).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ColRun {
    pub start: i64,
    pub end: i64,
    pub tag: ooxml_xmlscan::Token,
    pub min: i64,
    pub max: i64,
    pub min_attr: ooxml_xmlscan::Attr,
    pub max_attr: ooxml_xmlscan::Attr,
}

/// ColRuns returns the root start tag of cols (a <cols> element, any
/// prefix) and its runs in order. Comments, processing instructions and
/// whitespace between runs are skipped. Errors: a child other than col, a
/// missing or non-numeric min or max, min > max, runs out of order or
/// overlapping, a run past column XFD, and bytes xmlscan cannot lex.
pub fn col_runs(cols: &str) -> std::result::Result<(ooxml_xmlscan::Token, Vec<ColRun>), gostd::Error> {
    todo!()
}

/// colRun reads one <col> tag of cols: its min and max values and their
/// attributes, and its whole element end. It is part of ColRuns.
pub(crate) fn col_run(cols: &str, t: ooxml_xmlscan::Token) -> std::result::Result<(ColRun, i64), gostd::Error> {
    todo!()
}

/// MergeCell is one <mergeCell> of a <mergeCells> element: its whole
/// element span, its ref as written and that ref parsed
/// (formula.ParseArea).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MergeCell {
    pub start: i64,
    pub end: i64,
    pub ref_: String,
    pub area: xlsx_formula::Range,
}

/// MergeList is a <mergeCells> element read: its root start tag, where
/// its content ends (the start of </mergeCells>; Root.End for an empty
/// tag), its count attribute when it has one, and its cells in order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct MergeList {
    pub root: ooxml_xmlscan::Token,
    pub content_end: i64,
    pub count: ooxml_xmlscan::Attr,
    pub has_count: bool,
    pub cells: Vec<MergeCell>,
}

/// Merges reads a <mergeCells> element (any prefix). Errors: a child
/// other than mergeCell, a mergeCell without a ref or whose ref is not an
/// A1 cell or area, content other than whitespace and comments, and bytes
/// xmlscan cannot lex.
pub fn merges(merge_cells: &str) -> std::result::Result<MergeList, gostd::Error> {
    todo!()
}

/// FormulaTexts calls yield for each formula text of a
/// conditionalFormatting element (cfRule/formula), a dataValidations
/// element (dataValidation/formula1 and formula2) or a table part's root
/// (tableColumns/tableColumn/calculatedColumnFormula and
/// totalsRowFormula), local naming which: rule is the index of the
/// cfRule, dataValidation or tableColumn it belongs to (for a caller that
/// drops a whole rule), xml[start:end] the text as written (CDATA
/// sections included) and text its decoded value. Another local yields
/// nothing. An error from yield stops the walk and is returned.
pub fn formula_texts(local: &str, xml: &str, yield_: &mut dyn FnMut(i64, i64, i64, &str) -> std::result::Result<(), gostd::Error>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
