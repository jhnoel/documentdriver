use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CondRuleElement returns r, a rule in its stored form (sheet.CFRule:
/// Type and Operator schema values, Formulas stored texts), as a
/// <cfRule> element in the sheet's element prefix p: its attributes in
/// CT_CfRule's order (type, dxfId, priority, stopIfTrue, aboveAverage,
/// percent, bottom, operator, text, rank, stdDev, equalAverage; booleans
/// written only when not their schema default, as "1", or "0" for
/// aboveAverage, as Excel writes them), then a formula child per
/// formula. Excel's forms: `<cfRule type="cellIs" dxfId="2" priority="3"
/// operator="greaterThan"><formula>2</formula></cfRule>` and
/// `<cfRule type="top10" dxfId="1" priority="1" bottom="1" rank="4"/>`
/// (open-xml-sdk basicspreadsheet.xlsx and FilterByCF.xlsx, written by
/// Excel).
pub fn cond_rule_element(p: &str, r: &xlsx_sheet::CFRule) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// writeCondRule writes r to w as CondRuleElement describes.
pub(crate) fn write_cond_rule(w: &mut ooxml_splice::Writer, p: &str, r: &xlsx_sheet::CFRule) {
    todo!()
}

/// CondRuleSource is one rule of the block CondBlockElement writes:
/// Kept, the stored bytes of a rule kept as it is, or else Rule, written
/// as CondRuleElement writes it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct CondRuleSource {
    pub kept: String,
    pub rule: xlsx_sheet::CFRule,
}

/// CondBlockElement returns a <conditionalFormatting> element holding
/// rules in order. When old is the start tag in xml of the block it
/// replaces at the same areas (ending at oldEnd), the element keeps
/// that block's start and end tags, so its attributes and namespace
/// declarations stay as stored; when old is that block as an empty tag
/// (no rules, so none kept), a new element in its name copies its
/// attributes; else a new one in prefix p has sqref. A kept rule needs
/// an old start tag.
pub fn cond_block_element(p: &str, sqref: &str, rules: &[CondRuleSource], xml: &str, old: ooxml_xmlscan::Token, old_end: i64, has_old: bool) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// SpliceCondFormats returns xml (the sheet's conditionalFormatting
/// elements, blocks their sheet.ReadConditionalFormats) with the blocks
/// at the indexes remove taken out and add ("" for none) put in where
/// the first removed one was, or after the last block when none is
/// removed. Every other block keeps its bytes; the result is "" when no
/// block is left.
pub fn splice_cond_formats(xml: &str, blocks: &[xlsx_sheet::CFBlock], remove: &[i64], add: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// CondFormatsInside returns the indexes of the blocks that lie inside
/// at (each of a block's areas inside one of at's areas), in order. One
/// with a cell in at that does not lie inside it is a Rejection
/// (operation_failed at at, detail its range): the tool does not cut a
/// conditional format's range. A pivot table's block inside at is a
/// Rejection too (the pivot table names its rules), and with opaqueOK
/// false so is one holding markup the tool does not model. A block whose
/// sqref does not parse is left alone (a defect the input had).
pub fn cond_formats_inside(blocks: &[xlsx_sheet::CFBlock], sheet_name: &str, at: &[xlsx_sheet::SheetBox], opaque_ok: bool) -> std::result::Result<Vec<i64>, gostd::Error> {
    todo!()
}

/// CondBlockReplaceable returns nil when a set or delete may take out
/// block b: a pivot table's block is a Rejection (operation_failed at
/// at, detail its range; the pivot table names its rules), and with
/// opaqueOK false so is one holding markup the tool does not model.
pub fn cond_block_replaceable(b: &xlsx_sheet::CFBlock, sheet_name: &str, opaque_ok: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// NamedCondBlocks returns, in order, the indexes of the blocks whose
/// areas are areas (in the same order, as read shows them) and one of
/// whose rules has one of the priorities given: the blocks an entry of
/// read's conditional_formats, sent back, names. Read shows each rule's
/// priority, so an entry sent back names the block it was read from
/// (and every block at the same areas that shares one of its
/// priorities).
pub fn named_cond_blocks(blocks: &[xlsx_sheet::CFBlock], areas: &[xlsx_sheet::SheetBox], given: &[i64]) -> Vec<i64> {
    todo!()
}

/// RulePriorities returns the priorities of the rules of blocks, those
/// of the blocks at the indexes skip left out, and extra after them.
pub fn rule_priorities(blocks: &[xlsx_sheet::CFBlock], skip: &[i64], extra: &[i64]) -> Vec<i64> {
    todo!()
}

/// AssignPriorities returns the priority of each rule of a new block:
/// given[i] when set (a priority the plan names, or the one a rule keeps
/// from the rule it replaces), else the next after the largest of all
/// (every priority the sheet has, and every given one). used are the
/// priorities rules left on the sheet hold. A priority given twice, or
/// one used holds, is a Rejection at rules[i].priority; so is a next
/// priority past the largest int (2,147,483,647). own[i] (own may be
/// nil) marks given[i] as the priority the replaced rule at the same
/// index already held: it is not checked against used, nor against the
/// other rules given it that are own too, since a duplicate the input
/// already had (LibreOffice writes blocks sharing priorities, ClosedXML
/// rules of one block sharing one) is not one the write introduces.
pub fn assign_priorities(given: &[i64], own: &[bool], all: &[i64], used: &[i64]) -> std::result::Result<Vec<i64>, gostd::Error> {
    todo!()
}
