use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// NameID is the unit id of a defined name: "name:Tax" for workbook scope
/// (sheet ""), "name:Budget!Local" or "name:'Q1 Budget'!Local" for a name
/// scoped to a sheet (the sheet quoted as formula.SheetPrefix quotes it).
/// ParseRef parses it back.
pub fn name_id(sheet: &str, name: &str) -> String {
    todo!()
}

/// TableID is the address of a table: "table:Sales".
pub fn table_id(name: &str) -> String {
    todo!()
}
