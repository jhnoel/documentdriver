use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ShiftCols rewrites a <cols> element for e (chunk K8b): a column insert
/// moves runs at or after the point and widens a run that spans it (the
/// new columns take the run's attributes, as Excel does) and clips a
/// run at column XFD, dropping a run it pushes wholly past it (Excel
/// drops the formatting of columns pushed off the sheet; a run to 16384
/// keeps its end there); a delete shortens or removes the runs it
/// covers; a row edit returns xml as it is. Runs stay sorted and
/// disjoint; "" when every run goes.
pub fn shift_cols(xml: &str, e: &xlsx_formula::Edit) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// shiftCols is ShiftCols; with hold, the columns an insert pushes past
/// XFD are returned in a Held (ruling B52) at their positions after e: a
/// run pushed off whole with the text before it, the clipped columns of
/// a run that stays as a Tail, and the cols element's own tags when no
/// run is left.
pub(crate) fn shift_cols_(xml: &str, e: &xlsx_formula::Edit, hold: bool) -> std::result::Result<(String, Option<Rc<xlsx_edit::Held>>), gostd::Error> {
    todo!()
}
