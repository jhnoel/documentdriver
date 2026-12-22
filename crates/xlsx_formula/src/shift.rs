use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// EditKind is the kind of a structural edit of one sheet.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum EditKind {
    #[default]
    InsertRows = 0,
    DeleteRows = 1,
    InsertCols = 2,
    DeleteCols = 3,
}

/// Edit is a structural edit: Count rows or columns inserted before, or
/// deleted from, index At (1-based) of Sheet.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Edit {
    pub sheet: String,
    pub kind: EditKind,
    pub at: i64,
    pub count: i64,
}

impl Edit {
    /// Inverse is the edit that undoes e: an insert's inverse deletes what it
    /// inserted, and a delete's inverse inserts as many again.
    pub fn inverse(&self) -> Edit {
        todo!()
    }

    /// rows reports whether the edit inserts or deletes rows.
    pub(crate) fn rows(&self) -> bool {
        todo!()
    }

    /// insert reports whether the edit inserts rows or columns.
    pub(crate) fn insert(&self) -> bool {
        todo!()
    }

    /// limit returns MaxRows for a row edit and MaxCols for a column edit.
    pub(crate) fn limit(&self) -> i64 {
        todo!()
    }

    /// check returns a *Refusal when the edit is outside the sheet or names no sheet.
    pub(crate) fn check(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// Sheets is where a formula lives: Own is its sheet ("" for a
/// workbook-level defined name, where an unqualified reference has no
/// sheet), and Order is the workbook's sheets in tab order, which says
/// which sheets a 3-D span covers.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Sheets {
    pub own: String,
    pub order: Vec<String>,
}

impl Sheets {
    /// index returns the position of name in the sheet order, or -1 when absent.
    pub(crate) fn index(&self, name: &str) -> i64 {
        todo!()
    }
}

/// Shift rewrites the references in src that a row or column insert or
/// delete on e.Sheet moves, and copies every other byte verbatim; a
/// reference left in place keeps its text. Sheet names match ignoring
/// case. src should lex cleanly (Validate); Invalid tokens are copied.
///
/// Rules (assumptions for excel-smoke to check; docs/design.md, xlsx,
/// Formulas):
///   - Insert: a coordinate at or after At moves by Count; an area's ends
///     move independently, so an area spanning At grows.
///   - Delete: a reference wholly inside the deleted rows or columns
///     becomes #REF! (after its prefix, so Sheet2!A1 becomes Sheet2!#REF!);
///     an area that overlaps them partly is clipped to what remains.
///   - Absolute and relative coordinates move alike.
///   - Whole columns do not change on a row edit, nor whole rows on a
///     column edit.
///   - An area whose far end is the last row (column) keeps it there: it
///     reads "to the end of the sheet".
///   - A coordinate that would pass row 1,048,576 or column XFD refuses.
///   - References into another workbook ("[1]Sheet1!A1") are never
///     changed.
///   - A shift whose output would lex into other tokens than the ones
///     written refuses: in the malformed "#N/D1" ("#", N, "/", D1; no
///     error constant of ECMA-376 Part 1 §18.17.2), D1 moved to AL1
///     would read as the constant #N/A and the name L1.
///   - A 3-D reference whose span holds e.Sheet refuses when the edit
///     would move it; so does an unqualified reference when the formula
///     has no own sheet, and a span whose ends are not in Order.
///
/// The error is a *Refusal.
pub fn shift(src: &str, sh: &Sheets, e: &Edit) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// shiftToken returns the text of a Ref token after the edit.
pub(crate) fn shift_token(t: &Token, sh: &Sheets, e: &Edit) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// shiftRange applies the edit to one range on the edited sheet. gone
/// means the range was wholly deleted.
pub(crate) fn shift_range(r: Range, e: &Edit) -> (Range, bool, Option<Refusal>) {
    todo!()
}

/// limitName returns "row 1,048,576" for row edits and "column XFD" otherwise.
pub(crate) fn limit_name(e: &Edit) -> String {
    todo!()
}

/// Rename rewrites every sheet prefix in src that names old (ignoring
/// case), the ends of 3-D spans included, to name, quoting it when it
/// needs quotes (NeedsQuote: R10's re-quoting of names that look like
/// references) and dropping quotes only the old name needed; quotes no
/// name of the prefix needed are kept ('Sheet1'! stays quoted), and a
/// span written with its ends quoted apart stays so. References into
/// other workbooks, unqualified references and every other byte are
/// unchanged. Text in string literals (INDIRECT("Old!A1")) is not a
/// reference and is not changed.
pub fn rename(src: &str, old: &str, name: &str) -> String {
    todo!()
}

/// renameToken renames the sheet prefix in text to name when it names old
/// ignoring case. afterColon and apart are as for spanPrefix.
pub(crate) fn rename_token(text: &str, old: &str, name: &str, after_colon: bool, apart: bool) -> String {
    todo!()
}

/// quotedByChoice reports whether prefix pre was written in quotes that
/// none of its sheet names needs ('Sheet1'!): a rename keeps them, so
/// that renaming there and back restores the text whenever the
/// intermediate name needs no quotes either. Quotes a name needed are
/// not kept for a new name that needs none.
pub(crate) fn quoted_by_choice(pre: &Prefix) -> bool {
    todo!()
}

/// splitApart returns the two ends of a 3-D span prefix written with its
/// ends quoted apart ('Jan':'Mar'!, or one end bare: Jan:'My Sheet'!),
/// each as written; ok is false for any other prefix ('Jan:Mar'!,
/// Jan:Mar!, a single sheet).
pub(crate) fn split_apart(pre: &Prefix) -> Option<(String, String)> {
    todo!()
}

/// renamedEnd returns one end of a span written apart after a rename:
/// written as it was when it was not renamed (renamed false), else name,
/// quoted when it needs quotes or when the end was quoted though its old
/// name (was) needed none, or when keep asks to keep the quotes it had
/// (Rename's second pass, when a bare end ran into the other: 'S':A!
/// renamed back to S:A! would read as the columns S:A). renameToken
/// writes the span afresh instead when an end left bare needs quotes
/// ('S':0! renamed).
pub(crate) fn renamed_end(written: &str, was: &str, name: &str, renamed: bool, keep: bool) -> String {
    todo!()
}

/// quotedPrefix writes the prefix for sheet first or the span first:last
/// quoted as one ('Jan:Mar'!), "!" included, for names that hold no ":".
pub(crate) fn quoted_prefix(first: &str, last: &str) -> String {
    todo!()
}
