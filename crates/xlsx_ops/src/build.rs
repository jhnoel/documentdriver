use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// mustRef parses s as a reference, panicking when it does not parse.
pub(crate) fn must_ref(s: &str) -> xlsx_model::Ref {
    todo!()
}

/// AtCell is CellAddress s ("Budget!B2").
pub fn at_cell(s: &str) -> CellAddress {
    todo!()
}

/// AtRange is RangeAddress s.
pub fn at_range(s: &str) -> RangeAddress {
    todo!()
}

/// AtRows is RowsAddress s ("Budget!5:7").
pub fn at_rows(s: &str) -> RowsAddress {
    todo!()
}

/// AtCols is ColsAddress s ("Budget!C:E").
pub fn at_cols(s: &str) -> ColsAddress {
    todo!()
}

/// AtText is TextScope s (a range or "sheet:Name").
pub fn at_text(s: &str) -> TextScope {
    todo!()
}

/// AtSheet is SheetAddress s ("sheet:Budget" or "$name").
pub fn at_sheet(s: &str) -> SheetAddress {
    todo!()
}

/// AtName is NameAddress s ("name:Tax", "name:Budget!Local").
pub fn at_name(s: &str) -> NameAddress {
    todo!()
}

/// Ptr returns a pointer to v, for optional fields.
pub fn ptr<T: Clone + 'static>(v: &T) -> T {
    todo!()
}

/// AtTable is TableAddress s ("table:Sales").
pub fn at_table(s: &str) -> TableAddress {
    todo!()
}
