use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Drop is what DropSheet found in one formula.
///
/// (Go: `Drop`)
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct FormulaDrop {
    /// Text is the formula after the delete (src itself when unchanged).
    pub text: String,
    /// RefError says a reference became #REF!.
    pub ref_error: bool,
    /// Depends says the formula read the deleted sheet: a reference to it
    /// became #REF!, or a 3-D span lost it (its text may stay the same,
    /// but its value changes).
    pub depends: bool,
}

/// DropSheet rewrites src for deleting sheet name (ignoring case) from a
/// workbook whose sheets, in tab order before the delete, are order.
/// tables are the names of the tables on the deleted sheet. Every other
/// byte is copied verbatim.
///
/// The rules (Excel-authored corpus files store a whole reference to a
/// missing sheet as a bare #REF!, as in OFFSET(#REF!,,,#REF!); the 3-D
/// rule is Excel's documented one; neither is verified in Excel yet):
///   - A reference or a sheet-qualified name on the deleted sheet
///     (Gone!A1, 'Gone'!$A:$B, Gone!Rate, Gone!#REF!) becomes #REF!,
///     prefix and all.
///   - A structured reference to one of its tables (T[Qty], T[#All]) and
///     a table named bare (T) become #REF!.
///   - A 3-D span with the deleted sheet at one end narrows to the next
///     sheet inward (Jan:Mar!A1 without Jan is Feb:Mar!A1; a span left
///     with one sheet is written as that sheet, Feb!A1); a span that is
///     only the deleted sheet becomes #REF!; one with the deleted sheet
///     inside keeps its text (Depends is set: its value changes).
///   - References into another workbook ("[1]Gone!A1") and text in string
///     literals are never changed.
///
/// The error is a *Refusal: a function name qualified by the deleted
/// sheet (a macro sheet's function), a 3-D span with the deleted sheet
/// at one end and an end that is not in order, a valid formula that the
/// rewrite would leave invalid (a reference to the sheet that is an
/// operand of the intersection operator: A1 Gone!B1), and a rewrite whose
/// text would lex into other tokens however it is written, so that it
/// reads as another formula (Jan:Gone:Feb!A1 is the name Jan, the range operator and the span
/// Gone:Feb!A1; without Gone it would be Jan:Feb!A1, which reads as the
/// span Jan:Feb, as ECMA-376 Part 1 §18.17.2 lets a sheet prefix name
/// two sheets joined by ":" and Lex reads the longest prefix).
pub fn drop_sheet(src: &str, order: &[String], name: &str, tables: &[String]) -> std::result::Result<FormulaDrop, gostd::Error> {
    todo!()
}

/// dropToken returns the text of a Ref, Name or Func token after deleting
/// sheet name, recording in d what changed. afterColon and apart are as
/// for spanPrefix.
pub(crate) fn drop_token(t: &Token, order: &[String], name: &str, tables: &[String], after_colon: bool, apart: bool, d: &mut FormulaDrop) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// hasFold reports whether list holds s ignoring case.
pub(crate) fn has_fold(list: &[String], s: &str) -> bool {
    todo!()
}

/// mentionsAny reports whether folded (a casefold.Simple text) holds any
/// of names, ignoring case: the byte prefilter for table names.
pub(crate) fn mentions_any(folded: &str, names: &[String]) -> bool {
    todo!()
}
