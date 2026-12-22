use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// renameRestore is that comparison for one sheet.rename: fold says the
/// rename gives the sheet its input name back, so names are compared
/// ignoring case (a reference may spell the sheet in another case than
/// the sheet entry does).
#[derive(Clone)]
pub(crate) struct RenameRestore {
    pub(crate) env: Rc<Env>,
    pub(crate) fold: bool,
}

/// newRenameRestore returns the restorer for the rename of sheet ref to
/// name, or nil when ref still has its input name (or none, being new
/// in this plan): then no earlier rename of this sheet changed a
/// spelling there is to restore.
pub(crate) fn new_rename_restore(env: &Rc<Env>, ref_: &xlsx_edit::SheetRef, name: &str) -> std::result::Result<Option<RenameRestore>, gostd::Error> {
    todo!()
}

impl RenameRestore {
    /// text returns out, the rename of a formula whose input text was in,
    /// or in when the two differ only in how sheet prefixes are spelt.
    pub(crate) fn text(&self, in_: &str, out: &str) -> String {
        todo!()
    }

    /// cells writes the cell rewrites of sheet s. With r set and a part the
    /// input had: a rewrite whose input formula differs from it only in
    /// spelling is written as the input's formula text, and as the input
    /// cell's bytes when the cell now differs from the input cell only in
    /// the text of its <f>. The others are written with SetFormulaText.
    pub(crate) fn cells(&self, s: &xlsx_edit::Sheet, rewrites: &[FormulaRename]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// inputPart returns part's input bytes; ok is false for a part the
    /// input did not have.
    pub(crate) fn input_part(&self, part: &str) -> std::result::Result<Option<String>, gostd::Error> {
        todo!()
    }

    /// sameCell reports whether input cell was (its <c> bytes) and the cell
    /// now (cur) differ only in their <f> text, and the input's formula
    /// differs from out, the rename of cur's, only in spelling.
    pub(crate) fn same_cell(&self, was: &str, cur: &str, out: &str) -> bool {
        todo!()
    }
}

/// cellFormula returns the decoded text of cell element c's <f> and the
/// span of its raw content; ok is false when c has no <f> with text
/// only (CDATA or markup in it, or none at all).
pub(crate) fn cell_formula(c: &str) -> Option<(String, i64, i64)> {
    todo!()
}

/// inputCells returns the <c> elements of worksheet text src at the
/// cells of rewrites, by cell, as stored. A cell without an r attribute
/// that formula.ParseCell reads is not found (it is then written by
/// SetFormulaText).
pub(crate) fn input_cells(src: &str, rewrites: &[FormulaRename]) -> std::collections::BTreeMap<xlsx_formula::FormulaCell, String> {
    todo!()
}

impl RenameRestore {
    /// element returns out, the renamed top-level element local of sheet s,
    /// or the sheet's base element when the two differ only in the spelling
    /// of their formulas; open and closing wrap both for the walk, as
    /// RenameElement takes them ("" for extLst).
    pub(crate) fn element(&self, s: &xlsx_edit::Sheet, local: &str, out: &str, open: &str, closing: &str) -> String {
        todo!()
    }

    /// sameFormulas reports whether a and b, two texts of element run local
    /// (conditionalFormatting, dataValidations, hyperlinks, extLst, or a
    /// "table" part), are the same but for the texts of their formulas, and
    /// those differ only in spelling.
    pub(crate) fn same_formulas(&self, local: &str, a: &str, b: &str) -> bool {
        todo!()
    }
}

/// formulaSkeleton returns xml with the text of every formula of element
/// run local emptied, and those texts in order; ok is false when xml
/// cannot be walked.
pub(crate) fn formula_skeleton(local: &str, xml: &str) -> Option<(String, Vec<String>)> {
    todo!()
}

impl RenameRestore {
    /// names returns, for the renamed texts of the defined names (by index
    /// in document order, ascending, as Run collects them), each text or the
    /// input's text of that definedName when the two differ only in
    /// spelling: one walk of the definedName elements for all of them.
    pub(crate) fn names(&self, texts: &mut [xlsx_edit::NameText]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// inputNameText returns the decoded text of a definedName element's
/// input bytes orig (ok false from Original: an element the plan made),
/// when its content is text only.
pub(crate) fn input_name_text(orig: &str, ok: bool) -> Option<String> {
    todo!()
}

impl RenameRestore {
    /// table returns changed, the renamed text of table part part, or the
    /// part's input bytes when the two differ only in the spelling of their
    /// column formulas.
    pub(crate) fn table(&self, part: &str, changed: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}
