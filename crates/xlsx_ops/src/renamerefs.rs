use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// RenameTable rewrites a table part's text (xml, the whole part) for
/// sheet old becoming name: each calculatedColumnFormula and
/// totalsRowFormula (sheet.FormulaTexts' "table" kind) through
/// RenameChecked, an *InvalidFormula for one it refuses. It returns the new text and the number of formulas
/// changed; xml itself when none is.
pub fn rename_table(xml: &str, old: &str, name: &str) -> std::result::Result<(String, i64), gostd::Error> {
    todo!()
}

/// RenameExtLst rewrites a worksheet's extLst element (xml, as
/// edit.Sheet.Element returns it) for sheet old becoming name: the text
/// of every element whose local name is f (xm:f, the formula of the x14
/// conditional formats, data validations and sparklines and of the other
/// Excel extensions; sheet.ExtLstFormulas) through RenameChecked, CDATA
/// sections included (written back escaped); an *InvalidFormula for one
/// it refuses. It returns the new bytes and the number of formulas
/// changed; xml itself when none is. Errors: markup xmlscan cannot lex
/// and unbalanced tags.
pub fn rename_ext_lst(xml: &str, old: &str, name: &str) -> std::result::Result<(String, i64), gostd::Error> {
    todo!()
}

gostd::sentinel! {
    /// errNamesSheet stops ExtLstNamesSheet's walk at the first formula that
    /// may reference the sheet.
    pub(crate) fn err_names_sheet = "an extLst formula names the sheet"
}

/// ExtLstNamesSheet reports whether a worksheet's extLst element (xml,
/// as edit.Sheet.Element returns it) has an f formula (sheet.ExtLstFormulas,
/// CDATA included) that may reference sheet old (mayNameSheet: a parsed
/// sheet prefix, or old in the bytes of a formula that does not lex).
/// When the markup itself cannot be walked it falls back to old anywhere
/// in xml (nameInBytes), since what it names is unknown.
pub fn ext_lst_names_sheet(xml: &str, old: &str) -> bool {
    todo!()
}
