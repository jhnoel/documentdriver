use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// TableSpec is a new table as TableXML writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TableSpec {
    /// NS is the main namespace of the part (the sheet's).
    pub ns: String,
    /// ID is table@id, unique among the workbook's tables.
    pub id: i64,
    /// Name is both name and displayName.
    pub name: String,
    /// Box is the table's range, header row included.
    pub box_: xlsx_sheet::SheetBox,
    /// Header says the first row is the header row; without it the part
    /// says headerRowCount="0".
    pub header: bool,
    /// Columns are the tableColumn names as stored (ColumnName).
    pub columns: Vec<String>,
    /// Style is tableStyleInfo@name; "" writes no name (a table without
    /// a style).
    pub style: String,
}

/// tableXMLDecl is the declaration Excel writes on a table part.
pub(crate) const TABLE_XML_DECL: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n";

/// TableXML returns the text of a new table part for t. The error is a
/// name or column the writer cannot carry (not XML characters), or a
/// column count that is not the range's width.
pub fn table_xml(t: &TableSpec) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// ColumnName returns the tableColumn@name Excel stores for a header
/// cell's text: the SpreadsheetML escape of the text (sml.EscapeX: a
/// control character other than tab and line feed as _xHHHH_, a literal
/// escape's "_" as _x005F_), with a line feed and a tab, which EscapeX
/// keeps, written as _x000a_ and _x0009_: the lower-case form Excel
/// writes for a header with a line break (corpus: "Handle_x000a_Bars"),
/// since an attribute value cannot carry them through XML's whitespace
/// normalisation.
pub fn column_name(text: &str) -> String {
    todo!()
}

/// GeneratedColumns returns the column names Excel gives a table without
/// a header row: Column1 to Columnn (an English Excel; corpus
/// SingleCellTable.xlsx).
pub fn generated_columns(n: i64) -> Vec<String> {
    todo!()
}

/// HeaderCell is one header cell as table.add reads it: its column, and
/// its text when it holds text (OK false for an empty cell, a number, a
/// boolean, an error or a formula, Kind saying which).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HeaderCell {
    pub col: i64,
    pub text: String,
    pub ok: bool,
    pub kind: String,
}

/// CheckHeaders checks the header cells of a new table on sheetName, row
/// row, columns c1..c2 (cells by column; a missing column is an empty
/// cell): each must hold text that is not empty, and no two the same
/// ignoring case (Excel's rule for column names). It returns the column
/// names (ColumnName of each text), or a Rejection (operation_failed at
/// at, detail "header Budget!B1") naming the first cell at fault.
pub fn check_headers(sheet_name: &str, row: i64, c1: i64, c2: i64, cells: &std::collections::BTreeMap<i64, HeaderCell>) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}

/// headerRefusal is the operation_failed at at for header cell at.
pub(crate) fn header_refusal(at: &str, why: &str) -> Rejection {
    todo!()
}

/// TablePartsAdd returns the sheet's tableParts element (xml as
/// Sheet.Element gives it, "" when there is none) with a tablePart for
/// relationship rid appended and its count set to the number of parts.
/// p is the worksheet's prefix for the main namespace ("" or "x:"); root
/// the worksheet's start tag, whose relationships prefix the new
/// tablePart uses (one is declared on it when neither root nor the
/// element binds one).
pub fn table_parts_add(xml: &str, p: &str, root: &str, rid: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// TablePartsRemove returns the sheet's tableParts element xml without
/// the tablePart for relationship rid, its count set to what is left,
/// or "" when none is. found is false when no tablePart names rid (xml
/// is returned as it is).
pub fn table_parts_remove(xml: &str, rid: &str) -> std::result::Result<(String, bool), gostd::Error> {
    todo!()
}

/// tablePartsList is a tableParts element read: its start tag, where its
/// content ends, and each tablePart's relationship id and span.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TablePartsList {
    pub(crate) root: ooxml_xmlscan::Token,
    pub(crate) content_end: i64,
    pub(crate) rids: Vec<String>,
    pub(crate) spans: Vec<[i64; 2]>,
}

/// readTableParts reads xml, one tableParts element (any prefix). A
/// child other than tablePart, a tablePart without a prefixed id
/// attribute, or bytes xmlscan cannot lex is an error.
pub(crate) fn read_table_parts(xml: &str) -> std::result::Result<TablePartsList, gostd::Error> {
    todo!()
}

/// setTablePartsCount sets tableParts@count of xml to n (adding it when
/// absent).
pub(crate) fn set_table_parts_count(xml: &str, n: i64) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// ReadsTable reports whether formula src (as stored, no "=") refers to
/// table name (ignoring case): a structured reference to it (T[Qty],
/// T[#All], T[[#This Row],[Qty]]) or the name alone (T, a whole-table
/// reference). A reference into another workbook ("[1]!T[Qty]") is not
/// to it. inside says the formula is in the table itself, where a
/// structured reference without a table name ([@Qty]) is to it too.
pub fn reads_table(src: &str, name: &str, inside: bool) -> bool {
    todo!()
}

/// emptyTableParts returns base, a sheet's tableParts element as it was
/// before the plan (ok when there was one), when it holds no tablePart
/// (closedxml writes <x:tableParts count="0" />), else "": what is left
/// when the last table of the sheet is deleted.
pub(crate) fn empty_table_parts(base: &str, ok: bool) -> String {
    todo!()
}
