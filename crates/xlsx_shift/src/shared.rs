use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SharedGroup is one shared-formula group of the edited sheet before the
/// edit: its si, master cell, master text and ref, and its members
/// (master included), in document order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SharedGroup {
    pub si: i64,
    pub master: xlsx_formula::FormulaCell,
    pub text: String,
    pub ref_: xlsx_formula::Range,
    pub members: Vec<xlsx_formula::FormulaCell>,
}

/// SharedCell is what one member's <f> becomes after the edit, at its
/// post-edit cell: Shared with SI and (for a master) Ref and Text, or a
/// plain formula (Shared false) with Text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SharedCell {
    pub shared: bool,
    pub master: bool,
    pub si: i64,
    pub ref_: String,
    pub text: String,
}

/// PlanShared decides every group's fate under e (chunk K7b), pure:
/// formula.DecideShared per group; Keep keeps the si and writes the
/// shifted master text and ref; Split gives the first part the group's si
/// and each later part nextSI, nextSI+1, ... in group order, its own
/// master (the part's first member in row-major order) with the part's
/// text and ref; Unshare and Split's Children become plain formulas.
/// Members a delete removes are absent from the answer. Stats.Adjusted
/// counts the texts written that differ from what the member read
/// before (a master's text, a child written out); RefErrors the cells
/// whose formula gained #REF!.
pub fn plan_shared(groups: &[SharedGroup], next_si: i64, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit) -> std::result::Result<(std::collections::BTreeMap<xlsx_formula::FormulaCell, SharedCell>, Stats), gostd::Error> {
    todo!()
}
