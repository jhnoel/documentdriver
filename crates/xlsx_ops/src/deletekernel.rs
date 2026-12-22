use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Dropped is what deleting a sheet does to the formulas of one other
/// worksheet, or of a worksheet element.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Dropped {
    /// Rewrites are the cell formulas whose text changes (DropInSheet).
    pub rewrites: Vec<FormulaRename>,
    /// RefErrors are the cells (row, col) where a reference became #REF!.
    pub ref_errors: Vec<[i64; 2]>,
    /// Count is the number of texts rewritten (DropElement).
    pub count: i64,
    /// RefBlocks are the first areas (A1, no sheet) of the conditional
    /// formats and validations whose formula gained #REF! (DropElement).
    pub ref_blocks: Vec<String>,
    /// RefError says some reference became #REF!; Depends that some
    /// formula read the deleted sheet (formula.Drop).
    pub ref_error: bool,
    pub depends: bool,
}

/// DropInSheet returns the formula rewrites a worksheet (src its whole
/// text) needs when sheet name, with tables, is deleted from a workbook
/// whose tabs are order (formula.DropSheet on every <f> text). A
/// formula.Refusal becomes a Rejection (dropRefusal).
pub fn drop_in_sheet(src: &str, order: &[String], name: &str, tables: &[String]) -> std::result::Result<Dropped, gostd::Error> {
    todo!()
}

/// DropElement rewrites the formula texts of a worksheet's
/// conditionalFormatting or dataValidations elements (xml as
/// Sheet.Element returns it: one element or a run of siblings) for deleting sheet
/// name with tables (formula.DropSheet, through shift.RewriteFormulas);
/// any other element is returned as it is. Count is the number of texts
/// changed; RefBlocks the first area of each block (a conditional format,
/// a validation) whose formula gained #REF!.
pub fn drop_element(local: &str, xml: &str, order: &[String], name: &str, tables: &[String]) -> std::result::Result<(String, Dropped), gostd::Error> {
    todo!()
}

/// dropRefusal maps formula.DropSheet's *formula.Refusal onto an
/// operation_failed Rejection naming the reference; any other error
/// passes.
pub(crate) fn drop_refusal(err: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// mentionsTable reports whether src holds any of tables, ignoring case.
pub(crate) fn mentions_table(src: &str, tables: &[String]) -> bool {
    todo!()
}

/// DeleteParts are the texts DeleteGuard reads (the glue fills them with
/// Workspace.PartText): the chart parts the deleted sheet does not own,
/// every pivot cache definition, the workbook part, and each other
/// worksheet's extLst element (with the worksheet's name).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DeleteParts {
    pub charts: Vec<String>,
    pub pivot_caches: Vec<String>,
    pub workbook: String,
    pub ext_lsts: Vec<[String; 2]>,
}

/// DeleteGuard refuses deleting sheet name, with tables, when a
/// construct on deleteRefuses reads it and the delete cannot adjust it:
/// a chart elsewhere or a pivot cache that names the sheet (RenameGuard's
/// test); a pivot cache whose worksheetSource@name is one of the tables;
/// slicer or timeline caches in a workbook whose deleted sheet has
/// tables; and another worksheet's extLst (x14 conditional formats, data
/// validations, sparklines) with a formula that may reference the sheet
/// (ExtLstNamesSheet). Each is a Rejection,
/// operation_failed, the construct in the detail.
pub fn delete_guard(p: &DeleteParts, name: &str, tables: &[String]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// pivotTableSource finds a worksheetSource whose name is one of tables.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct PivotTableSource {
    pub(crate) tables: Vec<String>,
    pub(crate) found: String,
}

impl ooxml_tree::Visitor for PivotTableSource {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl PivotTableSource {
    /// Start checks a worksheetSource@name against the tables.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End does nothing.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf does nothing.
    pub fn leaf(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
