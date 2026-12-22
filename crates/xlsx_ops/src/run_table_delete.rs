use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TableDelete is table.delete.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TableDelete {
    #[tag(json = "at", doc = "The table, by the name read shows: table:Sales.")]
    pub at: TableAddress,
}

impl Spec for TableDelete {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTableDelete is table.delete's entry in the operation table.
// PORT: the Go variable opTableDelete (run_table_delete.go:27); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_table_delete() -> OpDef {
    todo!()
}

impl TableDelete {
    /// Run removes the table: not_found at at when no worksheet has a table
    /// of that name (ignoring case); operation_failed at at for the
    /// constructs tableReaders refuses (detail the first: "formula
    /// Budget!B2", "name Total", ...), a filter with criteria (detail
    /// "auto_filter table Sales"), and a table part with relationships of
    /// its own (detail "query table"); unreadable_target at at for a
    /// worksheet whose formulas cannot be scanned and may name the table
    /// (Workspace.LeavesAlone: one that never names it is left alone). Then the table part and
    /// the sheet's relationship to it go (Sheet.DropRelPart), and its
    /// tablePart (TablePartsRemove; the tableParts element goes with its
    /// last, unless the sheet held it empty before the plan: then it is put
    /// back as it was, so an add and a delete write nothing). Deleted: the
    /// table.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// tableAutoFilterXML returns the autoFilter child of the table part
/// text (its bytes), when it has one.
pub(crate) fn table_auto_filter_xml(text: &str) -> Option<String> {
    todo!()
}

/// tableReaders refuses deleting table t when anything refers to it
/// (ReadsTable), checked in this order, the first found named in the
/// detail: a defined name ("name Total"); on each worksheet in tab
/// order, a cell formula in row-major order ("formula Budget!B2"; a
/// structured reference without a table name counts inside the table),
/// a conditional format or data validation formula ("conditional
/// format on Budget", "data validation on Budget"), and an extension
/// list formula ("extension list of Budget"); another table's column
/// formula ("table Other"); a pivot cache whose source is the table; a
/// workbook with slicer or timeline caches. A worksheet or table that
/// cannot be scanned is unreadable_target at at, unless the worksheet's
/// text never names the table (Workspace.LeavesAlone).
pub(crate) fn table_readers(env: &Env, t: &xlsx_edit::TableRef, book: &BookTables) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// extFormulasRead reports whether a formula (an f element's text, such
/// as an x14 conditional format's xm:f) in the extension list ext refers
/// to table name.
pub(crate) fn ext_formulas_read(ext: &str, name: &str) -> bool {
    todo!()
}
