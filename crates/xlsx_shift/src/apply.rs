use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Refused is a structural edit refused because it would cut or move a
/// construct the tool cannot adjust (operation_failed; decision 12).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Refused {
    /// Construct names it as the contract's detail does ("a multi-cell
    /// array formula at Budget!B2:B5", "a pivot table on Budget").
    pub construct: String,
}

impl gostd::ErrorValue for Refused {
    fn message(&self) -> String {
        todo!()
    }
}

/// Report is what Apply did.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Report {
    /// Adjusted is the number of formulas rewritten, by sheet name (the
    /// edited sheet included when any of its formulas changed; a sheet
    /// with none is left out, the edited sheet always in).
    pub adjusted: std::collections::BTreeMap<String, i64>,
    /// RefErrors are the cells ("Budget!B2"), conditional formatting and
    /// validation blocks (their first area, "Budget!A1:C3") and names
    /// ("name:Tax") a delete turned into #REF! (the ref-error hazard).
    pub ref_errors: Vec<String>,
    /// Tables are the tables of the edited sheet whose part the edit
    /// rewrote, by name, in the sheet's order (Workspace.Tables, read's
    /// order). Every ref a table part holds lies inside table@ref, so a
    /// rewrite always moves or grows table@ref: read shows each one
    /// differently.
    pub tables: Vec<String>,
    /// Names are the defined names whose text the edit rewrote, by
    /// address ("name:Tax", "name:Budget!Local"), in the workbook's
    /// order (read's order).
    pub names: Vec<String>,
}

/// Apply performs e (formula.Edit: Sheet, Kind, At, Count) on ws (chunk
/// 10). It is the imperative shell over the pure rewrites: it reads the
/// inputs through the edit layer, computes every rewrite first (Guard
/// over Parts; SheetData and Element over the edited sheet's
/// Sheet.Pieces, and ExtLst over its extLst; OtherSheet over each other
/// worksheet's text, OtherElements over its conditionalFormatting and
/// dataValidations and OtherExtLst over its extLst (their formulas may
/// name the edited sheet), Released when it needs nothing; DefinedName
/// over each definedName; Table over
/// each table part of the sheet), and only when none refused writes them:
/// Sheet.SetPieces, Sheet.SetFormulaText per FormulaEdit (masters stay
/// shared) and Sheet.SetElement per rewritten element, the definedNames'
/// text (SetDefinedNameTexts, one call for all of them) and the table parts (SetPartText). It
/// marks values and formulas (Sheet.SetText does). The glue in
/// ops/structural.go records the edit in Env.Shifted. Errors are *Refused, *edit.Unreadable,
/// edit.ErrNotFound (the sheet) or a bug.
///
/// Another worksheet that cannot be edited is left alone when its text
/// holds no reference the edit moves (Workspace.LeavesAlone, contract
/// §10); otherwise its *edit.Unreadable stops the edit.
///
/// The edit must stay inside the grid: an insert that would push a cell
/// holding a value or a formula past row 1,048,576 (column XFD) refuses
/// (*Refused "a cell past row 1,048,576"), as does any reference
/// formula.Shift refuses; formatting alone pushed past it goes (ruling
/// C7: a cols run, a row's attributes, a cell with only a style). A
/// formula the shift must rewrite that does not lex is *edit.Unreadable
/// (ruling C2).
pub fn apply(ws: &Rc<xlsx_edit::Workspace>, e: &mut xlsx_formula::Edit) -> std::result::Result<Report, gostd::Error> {
    todo!()
}

/// otherElements computes the rewrites another worksheet s needs for e
/// outside its cells (sh.Own its name): the formulas of its conditional
/// formatting and data validations (OtherElements) and of its extension
/// list (OtherExtLst: x14 conditional formats, validations and
/// sparklines, ruling C9), by local name, only those that change, with
/// their stats given to addStats. It writes nothing.
pub(crate) fn other_elements_(s: &xlsx_edit::Sheet, sh: &xlsx_formula::Sheets, e: &xlsx_formula::Edit, add_stats: &mut dyn FnMut(&str, &Stats)) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
    todo!()
}

/// shiftError translates a kernel's error: an *Unlexed formula is the
/// op's unreadable target (*edit.Unreadable naming what holds it, ruling
/// C2); any other formula rewrite refusal is a structural refusal; a Refused or an edit.Unreadable stays; any other
/// is content of the sheet's parts the kernel cannot read (a malformed
/// sqref, a VML drawing that is not well formed), which the shift cannot
/// adjust safely: the op's own target is unreadable (contract §10), never
/// an internal error.
pub(crate) fn shift_error(err: &gostd::Error, sheet: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// guardParts checks each relationship separately, including multiple drawings.
pub(crate) fn guard_parts(ws: &xlsx_edit::Workspace, s: &xlsx_edit::Sheet, e: &xlsx_formula::Edit) -> std::result::Result<(), gostd::Error> {
    todo!()
}
