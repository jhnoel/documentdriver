use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TableAdd is table.add.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TableAdd {
    #[tag(json = "at", doc = "The table's range, its header row first: Budget!A1:D10.")]
    pub at: RangeAddress,
    #[tag(json = "name", doc = "The table's name, unique in the workbook among tables and defined names (ignoring case): starts with a letter, _ or \\; letters, digits, _ and . after; not a cell reference; at most 255 characters.")]
    pub name: String,
    #[tag(json = "header", doc = "The first row holds the column names (default true): each header cell holds text, not empty, no two the same ignoring case. false: the table has no header row and its columns are named Column1, Column2, ...")]
    pub header: Option<bool>,
    #[tag(json = "style", doc = "The table style's name: the workbook's default table style, one of its own table styles, or one another table of the workbook uses (the built-in styles are not listed in the tool yet). Left out: the workbook's default table style, or none when the workbook names none.")]
    pub style: Option<String>,
}

impl Spec for TableAdd {
    fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// opTableAdd is table.add's entry in the operation table.
// PORT: the Go variable opTableAdd (run_table_add.go:25); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn op_table_add() -> OpDef {
    todo!()
}

impl TableAdd {
    /// Run adds the table. A table with the name (ignoring case) at the same
    /// range of the same sheet, with the same header setting (and the same
    /// style when one is given) is already there: nothing is written. Then,
    /// before anything is written:
    ///
    ///   - not_found: the sheet; operation_failed at at: a sheet that is
    ///     not a worksheet, a Strict workbook, a range meeting another table
    ///     (detail the table), merged cells (detail "merged cells A1:B2"),
    ///     the sheet's filter (detail "auto_filter Budget!A1:C10"), a
    ///     multi-cell array formula or data table, or a pivot table's
    ///     location; a header cell CheckHeaders refuses (detail
    ///     "header Budget!B1"); operation_failed at name: another table or
    ///     a defined name with the name, ignoring case (detail "table T" or
    ///     "name T"); operation_failed at style: a style tableStyleNames
    ///     does not list; unreadable_target at at: a mergeCells, autoFilter
    ///     or pivot table the checks cannot read.
    ///   - The table part (TableXML; its id one past the largest id of the
    ///     package's table parts) is added beside the sheet with its
    ///     relationship (Sheet.AddTablePart), and the sheet's tableParts
    ///     gets its tablePart (TablePartsAdd).
    ///   - Changed: the table, as read lists it.
    pub fn run(&self, env: &Rc<Env>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// bookTables is what table.add and table.delete read of the workbook's
/// tables: every table of every worksheet (edit.Workspace.Tables), the
/// largest table@id of the package's table parts (0 for none), and each
/// table part's tableStyleInfo@name.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct BookTables {
    pub(crate) tables: Vec<xlsx_edit::TableRef>,
    pub(crate) max_id: i64,
    pub(crate) styles: std::collections::BTreeMap<String, String>,
}

/// surveyTables reads the workbook's tables. A worksheet whose
/// relationships cannot be read is unreadable_target at at (a table on
/// it could have the name); a table part that does not parse is left
/// out (contract section 10: its id and name are the input's defect).
pub(crate) fn survey_tables(env: &Env) -> std::result::Result<BookTables, gostd::Error> {
    todo!()
}

/// tableRoom refuses a new table on s at box when the range meets
/// another table of the sheet, merged cells, the sheet's filter, a
/// multi-cell array formula or data table, or a pivot table's location.
pub(crate) fn table_room(env: &Env, s: &xlsx_edit::Sheet, box_: xlsx_sheet::SheetBox, book: &BookTables) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// pivotLocation reads a pivot table part's location@ref.
pub(crate) fn pivot_location(env: &Env, part: &str) -> std::result::Result<xlsx_sheet::SheetBox, gostd::Error> {
    todo!()
}

/// headerNames reads the header row of a new table at box on s (one
/// scan of the row, Sheet.Each) and returns its column names
/// (CheckHeaders). A shared string that cannot be read is
/// unreadable_target at at.
pub(crate) fn header_names(env: &Env, s: &xlsx_edit::Sheet, box_: xlsx_sheet::SheetBox) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}
