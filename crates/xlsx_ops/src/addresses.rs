use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CellAddress is one cell: "Budget!B2".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct CellAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "Row")]
    pub row: i64,
    #[tag(go = "Col")]
    pub col: i64,
}

/// RangeAddress is a cell, an area, whole rows or whole columns:
/// "Budget!B2", "Budget!A1:D10", "Budget!5:7", "Budget!C:E". R1..C2 are
/// its bounds (whole rows cover every column, whole columns every row).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RangeAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "Kind")]
    pub kind: xlsx_formula::RangeKind,
    #[tag(go = "Single")]
    pub single: bool,
    #[tag(go = "R1")]
    pub r1: i64,
    #[tag(go = "C1")]
    pub c1: i64,
    #[tag(go = "R2")]
    pub r2: i64,
    #[tag(go = "C2")]
    pub c2: i64,
}

/// RowsAddress is a run of whole rows: "Budget!5:7" ("Budget!5:5" for
/// one).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct RowsAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "From")]
    pub from: i64,
    #[tag(go = "To")]
    pub to: i64,
}

/// ColsAddress is a run of whole columns: "Budget!C:E".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct ColsAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "From")]
    pub from: i64,
    #[tag(go = "To")]
    pub to: i64,
}

/// TextScope is where text.replace looks: a range (as RangeAddress) or a
/// whole sheet ("sheet:Budget", Whole).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TextScope {
    #[tag(embed)]
    pub range_address: RangeAddress,
    #[tag(go = "Whole")]
    pub whole: bool,
}

/// SheetAddress is a sheet: "sheet:Budget", or "$name", an earlier
/// sheet.add's `as` (Alias set until the runner resolves it).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SheetAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Alias")]
    pub alias: String,
}

/// NameAddress is a defined name: "name:Tax_Rate" (workbook scope) or
/// "name:Budget!Local" (Sheet the scope).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct NameAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Name")]
    pub name: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
}

/// NameScope is a defined name's scope: "workbook", or "sheet:Budget".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct NameScope {
    #[tag(go = "Raw")]
    pub raw: String,
    /// "" for workbook scope
    #[tag(go = "Sheet")]
    pub sheet: String,
}

/// Position is before or after, for insert ops.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct Position(pub String);

/// The positions.
pub const BEFORE: &str = "before";

pub const AFTER: &str = "after";

/// addressString returns v's string, or records invalid_plan.
pub(crate) fn address_string(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str) -> Option<String> {
    todo!()
}

/// badAddress records invalid_operation for an address.
pub(crate) fn bad_address(d: &mut cli::Decoder, v: Option<&cli::Value>, path: &str, err: Option<&gostd::Error>, want: &str) {
    todo!()
}

/// parseRange parses a sheet-qualified range of the kinds allowed.
pub(crate) fn parse_range(s: &str) -> std::result::Result<xlsx_model::Ref, gostd::Error> {
    todo!()
}

impl CellAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl RangeAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// rangeOf builds a RangeAddress from raw text s and parsed reference r.
pub(crate) fn range_of(s: &str, r: &xlsx_model::Ref) -> RangeAddress {
    todo!()
}

impl RowsAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl ColsAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl TextScope {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl SheetAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl NameAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl NameScope {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

impl Position {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// TableAddress is a table by its name: "table:Sales" (matched against
/// the workbook ignoring case when the op runs).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct TableAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Name")]
    pub name: String,
}

impl TableAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}
