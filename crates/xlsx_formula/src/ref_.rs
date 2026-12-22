use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Prefix is the qualifier in front of a Ref, Name or Func token, split
/// into its parts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Prefix {
    /// Text is the prefix as written, "!" included; "" when there is none.
    pub text: String,
    /// Book is the workbook between brackets ("1" for "[1]"), with any
    /// path written before the bracket in a quoted prefix; HasBook says a
    /// bracket was present.
    pub book: String,
    pub has_book: bool,
    /// First and Last are the sheet names, unquoted and unescaped. Last is
    /// set only for a 3-D span ("Jan:Mar").
    pub first: String,
    pub last: String,
    /// Quoted says the sheet part was written in quotes.
    pub quoted: bool,
}

impl Prefix {
    /// HasSheet reports whether the prefix names a sheet.
    pub fn has_sheet(&self) -> bool {
        todo!()
    }

    /// ThreeD reports whether the prefix names a span of sheets.
    pub fn three_d(&self) -> bool {
        todo!()
    }
}

/// SplitQualified splits the text of a Ref, Name or Func token into its
/// prefix and the rest (the cell, range, #REF!, name or function). ok is
/// false when a quoted prefix is malformed.
pub fn split_qualified(text: &str) -> Option<(Prefix, String)> {
    todo!()
}

/// prefixEnd returns the length of the prefix (through "!") at the start
/// of a token's text, or 0.
pub(crate) fn prefix_end(t: &str) -> i64 {
    todo!()
}

/// parsePrefix parses a prefix text that prefixEnd found.
pub(crate) fn parse_prefix(t: &str) -> (Prefix, bool) {
    todo!()
}

/// unquote strips the quotes of a quoted sheet name and undoes "”".
pub(crate) fn unquote(q: &str) -> String {
    todo!()
}

/// NeedsQuote reports whether a sheet name must be quoted in a reference:
/// it is empty, does not start with a letter, "_" or "\", holds a
/// character a name may not, or reads as a cell reference in A1 or R1C1
/// form (LooksLikeCellRef). It errs towards quoting, which is always
/// valid.
pub fn needs_quote(sheet: &str) -> bool {
    todo!()
}

/// SheetPrefix writes the prefix for a sheet or a 3-D span (last may be
/// ""), "!" included, quoting when either name needs it.
pub fn sheet_prefix(first: &str, last: &str) -> String {
    todo!()
}

/// quotedApart writes a 3-D span prefix with each end quoted on its own
/// ("'Jan':'My Sheet'!"), the form Excel-authored corpus files hold beside
/// Excel's usual 'Jan:My Sheet'! (prefixAt reads both).
pub(crate) fn quoted_apart(first: &str, last: &str) -> String {
    todo!()
}

/// writeSheetPrefix writes the sheet or 3-D span prefix, with its workbook, to b.
pub(crate) fn write_sheet_prefix(b: &mut String, book: &str, has_book: bool, first: &str, last: &str) {
    todo!()
}

/// ParseRefBody parses what follows a Ref token's prefix: a range, or
/// #REF! (isErr).
pub fn parse_ref_body(body: &str) -> Option<(Range, bool)> {
    todo!()
}
