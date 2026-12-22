use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RowFormat is row.format.
#[derive(Clone, Debug, Default, PartialEq)]
#[derive(godrive::Plan)]
pub struct RowFormat {
    #[tag(json = "at", doc = "The rows: Budget!5:7.")]
    pub at: RowsAddress,
    #[tag(json = "height", doc = "Row height in points, 0 to 409.")]
    pub height: Option<f64>,
    #[tag(json = "hidden", doc = "Hide (true) or show (false) the rows.")]
    pub hidden: Option<bool>,
}

impl Spec for RowFormat {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opRowFormat is row.format's entry in the operation table.
// PORT: the Go variable opRowFormat (run_row_format.go:18); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_row_format() -> OpDef {
    todo!()
}

impl RowFormat {
    /// Run (chunk G6) edits each row's start tag (Sheet.SetRowAttrs): height
    /// is ht with customHeight="1"; hidden is hidden="1" (false removes it).
    /// A row the sheet does not hold is created empty. A value the row
    /// already has (rowHolds) is not written again, so a row that has them
    /// all keeps its bytes. Changed: none (rows are not units); the result's
    /// parts show the sheet.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// rowHolds reports whether row attributes have already the number v in
/// attribute num (equal as a number) with the flag attribute true.
pub(crate) fn row_holds(attrs: &[xlsx_edit::AttrEdit], num: &str, flag: &str, v: Option<&f64>) -> bool {
    todo!()
}

/// attrValue returns the value of attribute name in attrs, "" when it
/// has none.
pub(crate) fn attr_value(attrs: &[xlsx_edit::AttrEdit], name: &str) -> String {
    todo!()
}
