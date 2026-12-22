use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// ShiftAutoFilter rewrites one worksheet <autoFilter> element for e on
/// its sheet: its ref (ShiftSqref; a filter a delete removes whole is
/// refused, as before), each filterColumn@colId (an offset from the
/// ref's first column: on a column edit it follows its column, and a
/// filterColumn whose column is deleted goes), and its sortState as
/// ShiftSortState does. A filter holding an extension list (x14
/// criteria) is refused when a column edit reaches its columns: the
/// tool does not read inside it.
pub fn shift_auto_filter(src: &str, e: &xlsx_formula::Edit) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// ShiftSortState rewrites one <sortState> element for e on its sheet:
/// sortState@ref and each sortCondition@ref shift as ShiftSqref shifts
/// them; a sortCondition a delete removes whole goes, and so does the
/// sortState when its own ref is removed whole ("" then).
pub fn shift_sort_state(src: &str, e: &xlsx_formula::Edit) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// filterFrame is one open element of shiftFilterXML: its tag, and
/// whether it goes (its whole span is removed at its end tag).
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct FilterFrame {
    pub(crate) tag: ooxml_xmlscan::Token,
    pub(crate) remove: bool,
}

/// shiftFilterXML rewrites src, one autoFilter or sortState element
/// (root), for e; see ShiftAutoFilter and ShiftSortState. An element
/// inside one that goes is not rewritten.
pub(crate) fn shift_filter_xml(src: &str, root: &str, e: &xlsx_formula::Edit) -> std::result::Result<String, gostd::Error> {
    todo!()
}
