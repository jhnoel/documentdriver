use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FilterOperatorEnum is the schema type of customFilter@operator.
pub const FILTER_OPERATOR_ENUM: &str = "x:ST_FilterOperator";

/// FilterKind is what a filterColumn's criteria element is.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum FilterKind {
    #[default]
    FilterNone = 0,
    FilterValues = 1,
    FilterCustom = 2,
    FilterOther = 3,
}

/// CustomFilter is one customFilter: Operator as stored ("" is the
/// schema default, equal) and Val, its value as decoded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CustomFilter {
    pub operator: String,
    pub val: String,
}

/// FilterColumn is one filterColumn of an autoFilter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FilterColumn {
    /// ColID is filterColumn@colId, the offset of the column from the
    /// filter's first column.
    pub col_id: i64,
    /// HiddenButton and NoButton are hiddenButton="1" and
    /// showButton="0" (the button settings; neither hides rows).
    pub hidden_button: bool,
    pub no_button: bool,
    /// Kind is what the criteria are.
    pub kind: FilterKind,
    /// Values and Blank are a FilterValues column's filter@val texts, in
    /// order, and filters@blank. Opaque is set when the filters element
    /// holds anything else (a dateGroupItem, a calendarType): criteria
    /// read cannot show faithfully.
    pub values: Vec<String>,
    pub blank: bool,
    /// Custom and And are a FilterCustom column's customFilter elements
    /// (one or two) and customFilters@and.
    pub custom: Vec<CustomFilter>,
    pub and: bool,
    /// What names the criteria element of a FilterOther column, or what
    /// makes a values or custom column Opaque.
    pub what: String,
    pub opaque: bool,
}

/// AutoFilter is a worksheet <autoFilter> read by ReadAutoFilter.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct AutoFilter {
    /// Root is the element's start tag.
    pub root: ooxml_xmlscan::Token,
    /// Ref is autoFilter@ref as decoded; Box is it parsed, RefOK whether
    /// it parsed as one area of cells.
    pub ref_: String,
    pub box_: SheetBox,
    pub ref_ok: bool,
    /// Columns are its filterColumn children in order.
    pub columns: Vec<FilterColumn>,
    /// Sort is set when it holds a sortState, Ext when an extension list,
    /// Other when another child or text.
    pub sort: bool,
    pub ext: bool,
    pub other: bool,
}

impl AutoFilter {
    /// Criteria reports whether any column of f has criteria (they hide
    /// rows), or f holds an extension list (Excel 2010 criteria).
    pub fn criteria(&self) -> bool {
        todo!()
    }
}

impl Index {
    /// AutoFilterSpans returns the byte spans of the top-level autoFilter
    /// elements (main namespace) the scan met, in order. A sheet has at most
    /// one; a scan of a file with two returns both.
    pub fn auto_filter_spans(&self) -> Vec<[i64; 2]> {
        todo!()
    }
}

/// ReadAutoFilter reads xml, one <autoFilter> element (any prefix) as
/// edit.Sheet.Element gives it. Errors: xml that is not one element
/// xmlscan can lex, a root other than autoFilter, a missing ref, a
/// filterColumn without a valid colId (0 to the grid's columns) or the
/// same colId twice. A ref that does not parse is not an error (RefOK).
pub fn read_auto_filter(xml: &str) -> std::result::Result<AutoFilter, gostd::Error> {
    todo!()
}

/// filterColumnOf reads the filterColumn element whose start tag is t
/// and which ends at end. It is part of ReadAutoFilter.
pub(crate) fn filter_column_of(xml: &str, t: ooxml_xmlscan::Token, end: i64) -> std::result::Result<FilterColumn, gostd::Error> {
    todo!()
}

/// filtersOf reads a <filters> element (start tag t, ending at end) into
/// col: its filter values and blank flag; anything else (a
/// dateGroupItem, a calendarType) makes col Opaque.
pub(crate) fn filters_of(xml: &str, t: ooxml_xmlscan::Token, end: i64, col: &mut FilterColumn) {
    todo!()
}

/// customOf reads a <customFilters> element (start tag t, ending at end)
/// into col: its and flag and customFilter children; anything else, or
/// none or more than two (the schema's bounds), makes col Opaque.
pub(crate) fn custom_of(xml: &str, t: ooxml_xmlscan::Token, end: i64, col: &mut FilterColumn) {
    todo!()
}

/// ShownColumn is one filterColumn as read shows it and
/// range.set_auto_filter takes it back: Col, the sheet column (1-based);
/// Values and Blank, or Custom and And, as FilterColumn holds them, the
/// operators in snake_case (ShownEnum).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShownColumn {
    pub col: i64,
    pub values: Vec<String>,
    pub blank: bool,
    pub custom: Vec<ShownCustom>,
    pub and: bool,
}

/// ShownCustom is one custom condition as read shows it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct ShownCustom {
    pub operator: String,
    pub value: String,
}

/// ShowAutoFilter returns the columns of f that read shows faithfully (a
/// list of values, or one or two custom conditions whose operators are
/// schema values), in stored order, and one reason for each thing it
/// leaves out: other criteria, button settings, a column outside the
/// filter's range, a sort state, an extension list, other markup. f's
/// ref must parse (RefOK); otherwise nothing is shown.
pub fn show_auto_filter(f: &AutoFilter) -> (Vec<ShownColumn>, Vec<String>) {
    todo!()
}
