use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// OtherExtLst rewrites the formulas of another worksheet's extension
/// list (xml its extLst element as edit.Sheet.Element returns it; sh.Own
/// its name) for e (ruling C9): every xm:f of its x14 conditional
/// formats, validations and sparklines (sheet.ExtLstFormulas) is
/// shifted with sh, as OtherElements shifts the sheet's own conditional
/// formatting and validation formulas. No cell of that sheet moves, so
/// the xm:sqref ranges stay. Stats.Adjusted counts the texts changed;
/// Stats.RefErrors are the first area (no sheet, as RewriteFormulas
/// gives them) of the sqref of each block (an x14 conditional format,
/// validation or sparkline) whose formula gained #REF!, once per block;
/// a block with no sqref, which the x14 schema does not allow, gives
/// none. A formula that does not lex and may name
/// e.Sheet is an *Unlexed. It returns xml itself when nothing changes.
pub fn other_ext_lst(xml: &str, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit) -> std::result::Result<(String, Stats), gostd::Error> {
    todo!()
}

/// extFrame is one open element of an extension list in extBlockAreas.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct ExtFrame {
    pub(crate) local: String,
    /// a flagged formula is inside it, not yet reported
    pub(crate) pending: bool,
    /// the text of its sqref child, if any
    pub(crate) sqref: String,
}

/// extBlockAreas returns the first area of the block of each formula
/// text of xml (an extLst element) that starts at one of starts (in
/// increasing order, as sheet.ExtLstFormulas edits give them), once per
/// block, in document order: a block is the nearest element around the
/// formula with an sqref child (an x14 conditionalFormatting,
/// dataValidation or sparkline); "" for a formula with no such element.
pub(crate) fn ext_block_areas(xml: &str, starts: &[i64]) -> std::result::Result<Vec<String>, gostd::Error> {
    todo!()
}
