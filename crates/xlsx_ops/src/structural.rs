use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// structural is the glue of the four structural ops (designer-owned):
    /// shift.Apply on the sheet (its real name), its Refused mapped to
    /// operation_failed at "at" with the construct as detail, and the report
    /// into the result (changed sheets, then the tables and names the shift
    /// rewrote, deleted address, ref errors).
    pub(crate) fn structural(&self, sheet_name: &str, ed: &mut xlsx_formula::Edit, deleted: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// count is an insert's count (default 1).
pub(crate) fn count(c: Option<&i64>) -> i64 {
    todo!()
}
