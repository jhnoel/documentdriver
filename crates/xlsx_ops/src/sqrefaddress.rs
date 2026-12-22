use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SqrefAddress is one or more areas of one sheet, as a data validation
/// stores them (ST_Sqref): the first range sheet-qualified and each
/// other one after a space, without sheet and without "$":
/// "Budget!A2:A10", "Budget!A2:A10 C2 D1:D5". A range may be a cell, an
/// area, whole rows or whole columns; Areas holds each one's bounds, in
/// the order written (whole rows and columns as the grid's: Budget!A:A
/// is A1:A1048576, the form Excel stores).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[derive(godrive::Plan)]
pub struct SqrefAddress {
    #[tag(go = "Raw")]
    pub raw: String,
    #[tag(go = "Sheet")]
    pub sheet: String,
    #[tag(go = "Areas")]
    pub areas: Vec<xlsx_sheet::SheetBox>,
}

impl SqrefAddress {
    /// DecodePlan implements cli.PlanDecoder.
    pub fn decode_plan(&mut self, v: Option<&cli::Value>, path: &str, d: &mut cli::Decoder) {
        todo!()
    }
}

/// ParseSqrefAddress parses s as a SqrefAddress: the shortest prefix of
/// s up to a space that model.ParseRef reads as a range (so that a
/// quoted sheet name may hold spaces), then the space-separated ranges
/// after it, each an A1 range without "!" or "$". The error is a
/// *model.AddressError.
pub fn parse_sqref_address(s: &str) -> std::result::Result<SqrefAddress, gostd::Error> {
    todo!()
}

/// AtSqref is SqrefAddress s, for tests and NewPlan; it panics on an
/// address that does not parse (a test's own mistake, never input).
pub fn at_sqref(s: &str) -> SqrefAddress {
    todo!()
}
