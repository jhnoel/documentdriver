use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Freeze derives the frozen-pane cell of h's first sheetView: the
/// first cell that scrolls, so that the rows above it and the columns
/// left of it stay in view (Excel's View > Freeze Panes at that cell).
/// On each axis that has a split it is the view's top-left cell
/// (topLeftCell, A1 when absent) moved xSplit columns right or ySplit
/// rows down; an axis without one starts at column A or row 1. The pane
/// must be frozen or frozenSplit; a frozen pane stores whole column and
/// row counts. The pane's own topLeftCell is where the lower pane is
/// scrolled and plays no part. frozen is false when there is no such pane, or both counts
/// are 0. ok is false when the pane is frozen but its numbers or the
/// view's top-left cell do not parse, or the cell falls outside the
/// grid: the fact cannot be derived.
pub fn freeze(h: &HeadInfo) -> (xlsx_formula::FormulaCell, bool, bool) {
    todo!()
}

/// splitCount parses a frozen pane's xSplit or ySplit: a whole,
/// non-negative count ("" is 0, the schema default).
pub(crate) fn split_count(s: &str) -> Option<i64> {
    todo!()
}
