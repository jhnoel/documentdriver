use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// opsHelp is `xlsx help ops` and opHelp `xlsx help <op>` (chunk G19c):
/// generated from ops.Ops with cli.OpsHelp and cli.OpHelp (Summary;
/// fields from cli.FieldDocs with an xlsx typeName: the address types as
/// "address", Grid as "rows of values", CellValue as "value", Position as
/// "before|after", NameScope as "workbook|sheet:Name"; rules' Msg; and for
/// structural ops and sheet.rename the Adjusts and Refuses lists as two
/// more paragraphs). Never a hand-written list.
pub(crate) fn ops_help() -> String {
    todo!()
}

/// operationDoc converts a table entry to the shared help representation.
pub(crate) fn operation_doc(d: &xlsx_ops::OpDef) -> cli::OpDoc {
    todo!()
}

/// xlsxTypeName names plan types as they appear in JSON.
pub(crate) fn xlsx_type_name(t: &'static str) -> String {
    todo!()
}

/// opHelp answers `xlsx help <op>`: false for a name that is no op.
pub(crate) fn op_help(name: &str) -> Option<String> {
    todo!()
}
