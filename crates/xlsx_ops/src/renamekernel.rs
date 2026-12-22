use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// FormulaRename is one formula cell to rewrite for a sheet rename.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaRename {
    pub row: i64,
    pub col: i64,
    pub text: String,
}

/// RenameInSheet returns the formula rewrites a worksheet (src its whole
/// text) needs when sheet old becomes name: formula.Rename of every <f>
/// text that changes; an *InvalidFormula (At the cell) for a formula
/// RenameChecked refuses. A byte prefilter for old (ignoring case) returns
/// nothing at once when the sheet cannot mention it. Only cell formulas;
/// the glue does defined names, CF and DV formulas, and hyperlink
/// locations with RenameText.
pub fn rename_in_sheet(src: &str, old: &str, name: &str) -> std::result::Result<Vec<FormulaRename>, gostd::Error> {
    todo!()
}

/// RenameText is formula.Rename for a hyperlink location ("Budget!A1",
/// "'Q1 Budget'!B2": a reference without "="), and for any stored
/// formula text.
pub fn rename_text(text: &str, old: &str, name: &str) -> String {
    todo!()
}

/// InvalidFormula is the error a rename kernel returns for a formula that
/// names the renamed sheet and does not lex cleanly (RenameChecked): At
/// is where, when the kernel knows (a cell such as C1), else "".
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct InvalidFormula {
    pub at: String,
}

impl gostd::ErrorValue for InvalidFormula {
    fn message(&self) -> String {
        todo!()
    }
}

/// RenameChecked is formula.Rename of text for sheet old becoming name,
/// with ok false when text does not lex cleanly (formula.Validate) and
/// names old: in a token the rewrite changes, or anywhere in its bytes
/// (bare or with apostrophes doubled, ignoring case), since a reference
/// inside an invalid stretch would keep the old name. An invalid formula
/// that does not name old is returned as it is.
pub fn rename_checked(text: &str, old: &str, name: &str) -> Option<String> {
    todo!()
}

/// nameInBytes reports whether sheet name old is anywhere in text, bare
/// or with apostrophes doubled (as a quoted sheet prefix spells it),
/// ignoring case: the conservative test for a formula that does not lex
/// cleanly, where a reference inside an invalid stretch cannot be told
/// from other text.
pub(crate) fn name_in_bytes(text: &str, old: &str) -> bool {
    todo!()
}

/// mayNameSheet reports whether formula text may reference sheet old:
/// a sheet prefix of this workbook naming it (namesSheet) when text lexes
/// cleanly (formula.Validate), else old anywhere in its bytes
/// (nameInBytes), the test RenameChecked refuses by.
pub(crate) fn may_name_sheet(text: &str, old: &str) -> bool {
    todo!()
}
