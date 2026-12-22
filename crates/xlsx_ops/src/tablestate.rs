use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// tableContentType is a table part's content type.
pub(crate) const TABLE_CONTENT_TYPE: &str = "application/vnd.openxmlformats-officedocument.spreadsheetml.table+xml";

/// pivotTableRel is a sheet's relationship to a pivot table part.
pub(crate) const PIVOT_TABLE_REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships/pivotTable";

gostd::sentinel! {
    /// errNoLocation is a pivot table part without a location@ref the tool
    /// can parse.
    pub(crate) fn err_no_location = "the pivot table has no location the tool can read"
}

/// tableStyleNames returns the table style names a new table may take,
/// in order, and the workbook's default (tableStyles@defaultTableStyle,
/// "" when its styles part names none): the default, the styles part's
/// own tableStyle names, and the tableStyleInfo names of the workbook's
/// table parts (book.styles). The tool holds no list of Excel's built-in
/// styles (they are not in the repository's schemas), so a built-in
/// style is accepted only where the workbook already names it. A styles
/// part that does not parse is unreadable_target at style.
pub(crate) fn table_style_names(env: &Env, book: &BookTables) -> std::result::Result<(Vec<String>, String), gostd::Error> {
    todo!()
}

/// stylesPart returns the workbook's styles part ("" when it has none).
pub(crate) fn styles_part(env: &Env) -> std::result::Result<String, gostd::Error> {
    todo!()
}
