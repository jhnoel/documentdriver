use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FormulaEdit is one formula cell of another sheet to rewrite: its new
/// <f> text (stored form). Shared groups keep their type, ref and si
/// (on another sheet no cell moves, so only a master's text changes).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaEdit {
    pub row: i64,
    pub col: i64,
    pub text: String,
}

/// OtherSheet returns the formula rewrites another worksheet needs for e
/// (src its whole text, sh.Own its name): a byte prefilter for e.Sheet's
/// name (bare or quoted, ignoring case) returns nothing at once for a
/// sheet that cannot reference it; otherwise one sheet.Scan finds every
/// <f> with text and formula.Shift rewrites it. Stats.RefErrors are the
/// cells (A1, no sheet) that gained #REF!. A formula that does not lex
/// cleanly (formula.Validate fails) and mentions the sheet's name is an
/// *Unlexed naming the cell (unreadable_target, ruling C2).
pub fn other_sheet(src: &str, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit) -> std::result::Result<(Vec<FormulaEdit>, Stats), gostd::Error> {
    todo!()
}

/// DefinedName rewrites one definedName's stored formula for e (sh.Own
/// the name's localSheetId sheet, "" for workbook scope): formula.Shift,
/// and whether it gained #REF!.
pub fn defined_name(text: &str, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit) -> std::result::Result<(String, bool), gostd::Error> {
    todo!()
}

/// mayName is OtherSheet's byte prefilter: whether src may hold a
/// reference to sheet (its name, bare or quoted, ignoring case, or an
/// entity or character reference that could spell it).
pub(crate) fn may_name(src: &str, sheet: &str) -> bool {
    todo!()
}

/// OtherElements rewrites the formulas of another worksheet's
/// conditionalFormatting or dataValidations elements (local; xml every
/// occurrence's bytes in document order, as edit.Sheet.Element returns
/// them) for e: on another sheet no cell moves, so the sqrefs stay and
/// each formula text is shifted with sh (sh.Own the other sheet's name),
/// which moves only its references to e.Sheet (RewriteFormulas).
pub fn other_elements(local: &str, xml: &str, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit) -> std::result::Result<(String, Stats), gostd::Error> {
    todo!()
}

/// RewriteFormulas rewrites every formula text of a worksheet's
/// conditionalFormatting or dataValidations elements (local; xml every
/// occurrence's bytes in document order, as edit.Sheet.Element returns
/// them) with fn, their ranges kept: a rewrite of references to another
/// sheet (OtherElements; ops' sheet.delete). Stats.Adjusted counts the
/// texts changed; Stats.RefErrors are the first area of each block
/// (a conditionalFormatting element, a dataValidation) whose formula
/// gained #REF!, once per block. It returns xml itself when nothing
/// changes; the bytes between the elements are kept.
pub fn rewrite_formulas(local: &str, xml: &str, fn_: &mut dyn FnMut(&str) -> std::result::Result<String, gostd::Error>) -> std::result::Result<(String, Stats), gostd::Error> {
    todo!()
}

/// ExtLst refuses the edited sheet's extension list (xml, its extLst
/// element; sh.Own the sheet's name) when e would move a reference of
/// one of its formulas (the xm:f of x14 conditional formats, validations
/// and sparklines): their xm:sqref ranges would have to move too, which
/// the tool does not do, so the structural list refuses x14 extension
/// references on the edited sheet (ruling C9; another sheet's are
/// rewritten by OtherExtLst). A formula that does not lex and may name e.Sheet is
/// an *Unlexed, as in OtherSheet.
pub fn ext_lst(xml: &str, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// blockFormula is the Unlexed of a formula in a worksheet element
/// (local: conditionalFormatting, dataValidations or extLst) of sheet.
pub(crate) fn block_formula(local: &str, sheet: &str) -> Unlexed {
    todo!()
}
