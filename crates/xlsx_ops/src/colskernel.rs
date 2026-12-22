use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SetColumns returns cols (the sheet's <cols> element as Sheet.Element
/// gives it, "" for none, prefix the sheet's) with columns from..to
/// given width (customWidth="1"), hidden (hidden="1"; false removes it)
/// and/or style (col@style, a cellXfs index: range.format on whole
/// columns; 0 removes it), each nil to leave alone: col runs covering the range are split at its ends so the
/// range has runs of its own; attributes of the parts outside are kept;
/// a column with no run gets one (min, max, and width when given, else
/// the sheet default width 8.43 is not invented: a hidden-only run
/// without width carries no width). Runs stay sorted and disjoint and
/// adjacent identical runs are not merged (bytes elsewhere stay). A run
/// that already has the values (colHolds) is kept whole, not split, and a
/// column with no run gets none when the values are what a column
/// without one has (no width, shown, style 0): when nothing changes, cols
/// is returned as it was ("" stays "").
/// Errors: from > to, a run that does not parse.
pub fn set_columns(cols: &str, prefix: &str, from: i64, to: i64, width: Option<&f64>, hidden: Option<&bool>, style: Option<&i64>) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// colHolds reports whether the col start tag t of cols already has the
/// values SetColumns would give it (each nil one is not asked): width
/// equal as a number with customWidth true, hidden as hidden says it
/// (absent is shown), style equal (absent is 0). An attribute that does
/// not parse does not hold.
pub(crate) fn col_holds(cols: &str, t: ooxml_xmlscan::Token, w: Option<&f64>, h: Option<&bool>, s: Option<&i64>) -> bool {
    todo!()
}

/// colAttrEdits returns the edits for width (and customWidth), hidden
/// and style in the fixed order min, max, width, customWidth, hidden,
/// style, removing a nil-guarded hidden and style when their value
/// removes them. It is the attribute half of SetColumns.
pub(crate) fn col_attr_edits(w: Option<&f64>, h: Option<&bool>, s: Option<&i64>) -> Vec<ooxml_xmlscan::AttrEdit> {
    todo!()
}

/// newCol returns a <col/> tag for columns a..b with the given format,
/// as xmlscan.EditTag on a bare <col/> of the sheet's prefix; new
/// attributes appear in the fixed order min, max, width, customWidth,
/// hidden, style.
pub(crate) fn new_col(prefix: &str, a: i64, b: i64, w: Option<&f64>, h: Option<&bool>, s: Option<&i64>) -> std::result::Result<String, gostd::Error> {
    todo!()
}
