use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// maxLines bounds count on the row and column operations, as docx bounds
/// its structural edits.
pub(crate) const MAX_LINES: i64 = 1000;

/// RowInsertSpec is row.insert: count empty rows before or after the row
/// at, a table row such as slide3/s17/row:2.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RowInsertSpec {
    #[tag(json = "at", doc = "A table row, such as slide3/s17/row:2 (1-based, as read lists the table's cells).")]
    pub at: String,
    #[tag(json = "position", plan = "needed", enum_ = "before,after")]
    pub pos: Opt<String>,
    #[tag(json = "count", doc = "How many rows, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for RowInsertSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// RowDeleteSpec is row.delete: count rows from the row at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RowDeleteSpec {
    #[tag(json = "at", doc = "A table row, such as slide3/s17/row:2: the first row deleted.")]
    pub at: String,
    #[tag(json = "count", doc = "How many rows, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for RowDeleteSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// ColumnInsertSpec is column.insert: count empty columns before or after
/// the grid column at, such as slide3/s17/column:2.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ColumnInsertSpec {
    #[tag(json = "at", doc = "A table's grid column, such as slide3/s17/column:2 (1-based; cell:C of a row is column C).")]
    pub at: String,
    #[tag(json = "position", plan = "needed", enum_ = "before,after")]
    pub pos: Opt<String>,
    #[tag(json = "count", doc = "How many columns, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for ColumnInsertSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

/// ColumnDeleteSpec is column.delete: count grid columns from the column
/// at.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ColumnDeleteSpec {
    #[tag(json = "at", doc = "A table's grid column, such as slide3/s17/column:2: the first column deleted.")]
    pub at: String,
    #[tag(json = "count", doc = "How many columns, 1 to 1000; default 1.")]
    pub count: Opt<i64>,
}

impl PlanOp for ColumnDeleteSpec {
    fn op_name(&self) -> String {
        todo!() // PORT: call the method of the same name
    }
}

impl RowInsertSpec {
    /// opName returns "row.insert" for a RowInsertSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl RowDeleteSpec {
    /// opName returns "row.delete" for a RowDeleteSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl ColumnInsertSpec {
    /// opName returns "column.insert" for a ColumnInsertSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

impl ColumnDeleteSpec {
    /// opName returns "column.delete" for a ColumnDeleteSpec operation.
    pub(crate) fn op_name(&self) -> String {
        todo!()
    }
}

/// lineSuffix splits a row or column address, slide3/s17/row:2 or
/// $name/column:3, into the object's address and the 1-based line. l
/// names the suffix wanted; any other suffix, or none, is an error.
pub(crate) fn line_suffix(at: &str, l: pptx_ops_edit::Line) -> std::result::Result<(String, i64), gostd::Error> {
    todo!()
}

impl Compiler {
    /// lineOp compiles a row or column operation's address and count: the
    /// slide and object of the table, the line and the count (default 1).
    pub(crate) fn line_op(&mut self, at: &str, l: pptx_ops_edit::Line, count: Opt<i64>) -> (String, String, i64, i64) {
        todo!()
    }

    /// position compiles an insert's required position, before or after.
    pub(crate) fn position(&mut self, pos: &Opt<String>, at: &str) -> bool {
        todo!()
    }
}

/// LineInsert is row.insert or column.insert: Count empty rows (or
/// columns) before or after line At (1-based) of the table frame Target
/// on Slide (edit.Workspace.InsertLines).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LineInsert {
    pub slide: String,
    pub target: String,
    pub line: pptx_ops_edit::Line,
    pub at: i64,
    pub count: i64,
    pub after: bool,
    /// the plan's, for the sizes in messages
    pub units: pptx_ops_prop::Units,
}

impl Op for LineInsert {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl LineInsert {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply inserts the rows or columns.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// LineDelete is row.delete or column.delete: Count rows (or columns)
/// from line At (1-based) of the table frame Target on Slide
/// (edit.Workspace.DeleteLines).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LineDelete {
    pub slide: String,
    pub target: String,
    pub line: pptx_ops_edit::Line,
    pub at: i64,
    pub count: i64,
    /// the plan's, for the sizes in messages
    pub units: pptx_ops_prop::Units,
}

impl Op for LineDelete {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl LineDelete {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply deletes the rows or columns.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// tableErr classifies a table edit's failure at the address the plan
/// wrote (addr): a size outside its schema range (edit.SizeError) is
/// unreadable_target when the file stores it and operation_failed when
/// the edit would write it, both at at and in the plan's units u; an
/// unreadable grid is unreadable_target at at, a merge the delete would
/// cut or a delete of every line operation_failed at at, an object that
/// is not a table or a line it lacks not_found at at (addrNotFound),
/// each worded without the edit layer's prefix; the rest stand.
pub(crate) fn table_err(addr: &str, u: &pptx_ops_prop::Units, err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// unitName names u as messages write a length: "pt" or "EMU".
pub(crate) fn unit_name(u: &pptx_ops_prop::Units) -> String {
    todo!()
}

/// lineAddr returns a row or column address as a plan writes it
/// (slide3/s17/row:2, $t/column:1).
pub(crate) fn line_addr(slide: &str, id: &str, l: pptx_ops_edit::Line, at: i64) -> String {
    todo!()
}

impl Tx {
    /// lineID returns the a16:rowId or a16:colId value for key (edit.LineIDs):
    /// FNV-1a over a salt and the key. The salt is one GUID from the
    /// transaction's id source, drawn when the plan first needs an id, so a
    /// fixed source gives the same ids and the real one ids no other plan
    /// shares (PowerPoint's ids look random), and an operation's ids do not
    /// depend on how many other operations of the plan drew GUIDs before it.
    pub(crate) fn line_id(&self, key: &str) -> u32 {
        todo!()
    }
}
