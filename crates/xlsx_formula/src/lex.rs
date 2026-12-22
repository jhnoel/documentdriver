use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Lex splits a stored formula into tokens. It never fails: text it cannot
/// classify becomes an Invalid token, and the token texts always
/// concatenate back to s. It is a single forward pass with no recursion.
pub fn lex(s: &str) -> Vec<Token> {
    todo!()
}

/// next classifies the token at s[i:] and returns its kind and end, which
/// is always past i.
pub(crate) fn next(s: &str, i: i64) -> (Kind, i64) {
    todo!()
}

/// afterBang lexes what follows a reference prefix ending at j (just past
/// "!"). A prefix with nothing it can qualify is Invalid.
pub(crate) fn after_bang(s: &str, j: i64) -> (Kind, i64) {
    todo!()
}

/// identifier lexes a name starting at s[i:] and classifies it by what
/// follows: "(" makes a function, "[" a table reference.
pub(crate) fn identifier(s: &str, i: i64) -> (Kind, i64) {
    todo!()
}

/// refEnd returns the end of a reference at s[i:] (an area, cell, whole
/// columns or whole rows) when the text there is one and is not the start
/// of a longer name or a function call; 0 otherwise.
pub(crate) fn ref_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// refBoundary reports whether a reference may end at s[e]: at the end, or
/// before a character that cannot continue a name or open a call.
pub(crate) fn ref_boundary(s: &str, e: i64) -> bool {
    todo!()
}

/// prefixAt returns the end (past "!") of a reference prefix at s[i:], or
/// 0 when there is none. A prefix is an optional workbook in brackets
/// ("[1]", taken literally up to the first "]"), then "!" alone or one or
/// two sheet names joined by ":" (a 3-D span), each bare or quoted, then
/// "!". A quoted name may hold the workbook itself ("'[1]Sheet 1'!").
/// Excel writes a 3-D span quoted as a whole ("'Jan:Mar'!"); two names
/// quoted apart ("'a':'b'!") are accepted as Excel-authored corpus files
/// hold them.
pub(crate) fn prefix_at(s: &str, i: i64) -> i64 {
    todo!()
}

/// sheetPart returns the end of a quoted or bare sheet name at s[i:], or 0.
pub(crate) fn sheet_part(s: &str, i: i64) -> i64 {
    todo!()
}

/// sheetRunEnd skips the characters an unquoted sheet name may hold.
pub(crate) fn sheet_run_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// nameEnd returns the end of the name starting at s[i:].
pub(crate) fn name_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// quotedEnd returns the end of the quoted name starting at s[i] == '\”,
/// just past the closing quote, with "”" as an escaped quote; -1 if it is
/// not closed.
pub(crate) fn quoted_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// bracketEnd returns the end of the balanced bracket group starting at
/// s[i] == '[', where "'" escapes the next character; -1 if it is not
/// closed.
pub(crate) fn bracket_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// lexString returns String and the end past the string literal at s[i:], or Invalid when unterminated.
pub(crate) fn lex_string(s: &str, i: i64) -> (Kind, i64) {
    todo!()
}

/// numberEnd returns the end of the number at s[i:].
pub(crate) fn number_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// errorLiteralLen returns the length of the error literal s starts with,
/// ignoring case, or 0.
pub(crate) fn error_literal_len(s: &str) -> i64 {
    todo!()
}

/// isSpace reports whether c is a space, tab, carriage return, or newline.
pub(crate) fn is_space(c: u8) -> bool {
    todo!()
}

/// isNameStart and isNameChar follow the defined-name rules of [MS-XLSX]
/// §2.2.2 (name-start-character, name-character) for ASCII: a letter, "_"
/// or "\\" to start, then also digits, "." and "?". Every other valid
/// non-ASCII character counts as a letter: Excel-authored corpus files
/// hold sheet names with punctuation such as U+30FB unquoted and formulas
/// with typographic quotes it read as names.
pub(crate) fn is_name_start(r: char) -> bool {
    todo!()
}

/// isNameChar reports whether r can appear in a defined name after its first character.
pub(crate) fn is_name_char(r: char) -> bool {
    todo!()
}
