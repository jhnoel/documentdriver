use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Kind is the class of a token.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Invalid = 0,
    Space = 1,
    Number = 2,
    String = 3,
    Ref = 4,
    Func = 5,
    Op = 6,
    Comma = 7,
    Semicolon = 8,
    LParen = 9,
    RParen = 10,
}

impl Kind {
    /// String names the kind.
    pub fn string(self) -> String {
        todo!()
    }
}

/// Token is one lexed token: its kind, its text (a substring of the
/// input, never a copy) and the byte offset where it starts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub pos: i64,
}

/// Lex splits a stored formula into tokens. It never fails and never
/// panics: text it cannot classify becomes an Invalid token, and the
/// token texts always concatenate back to s. It is a single forward
/// pass with no recursion, allocating the token slice in proportion to
/// the input and copying no token text.
pub fn lex(s: &str) -> Vec<Token> {
    todo!()
}

/// Join concatenates the token texts: for the tokens of Lex(s) it is s.
/// It sizes its buffer from the last token's end, which for Lex tokens
/// is the input length; for other tokens that is only a size hint.
pub fn join(toks: &[Token]) -> String {
    todo!()
}

impl Token {
    /// NumberValue returns the value and unit of a Number token: the value
    /// is the numeric part parsed as a finite float64 and the unit is the
    /// letter suffix after it ("" for a plain number), so 1IN gives 1 and
    /// "IN", 0.5DL gives 0.5 and "DL" and 1E-4 gives 0.0001 and "". ok is
    /// false for a token that is not a Number and for a number that does
    /// not parse to a finite value (1E400 overflows). The unit is not
    /// validated here: the closed unit list is the later layers' decision.
    pub fn number_value(&self) -> Option<(f64, String)> {
        todo!()
    }
}

/// next classifies the token at s[i:] and returns its kind and end,
/// which is always past i.
pub(crate) fn next(s: &str, i: i64) -> (Kind, i64) {
    todo!()
}

/// lexString returns the kind and end of the string literal at s[i:]:
/// String past the closing quote, or Invalid to the end of s when the
/// string is unterminated. A doubled quote ("") is an escaped quote and
/// does not close.
pub(crate) fn lex_string(s: &str, i: i64) -> (Kind, i64) {
    todo!()
}

/// nameToken returns the kind and end of the name starting at s[i:]: a
/// Func when a single name is immediately followed by "(", otherwise a
/// Ref, including a reference with a Sheet.N! or Name! prefix.
pub(crate) fn name_token(s: &str, i: i64) -> (Kind, i64) {
    todo!()
}

/// refPrefix returns the index just past a reference prefix ending at
/// the first name's end j, and whether there is one: Name! or
/// Sheet.5! (a name, a dot, digits, "!").
pub(crate) fn ref_prefix(s: &str, j: i64) -> Option<i64> {
    todo!()
}

/// refEnd returns the end of the reference at s[i:], whose first name
/// starts at i: dot-separated names where each name may carry a
/// [digits] index, as Char.Size[2] and Controls.Row_1.Y. A dot or
/// bracket that does not continue the reference is left for the next
/// token, so the scan stays lossless on malformed references.
pub(crate) fn ref_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// nameEnd returns the end of the name starting at s[i:].
pub(crate) fn name_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// bracketEnd returns the end of a [digits] index at s[j:], or j when
/// there is none.
pub(crate) fn bracket_end(s: &str, j: i64) -> i64 {
    todo!()
}

/// numberEnd returns the end of the number at s[i:], unit included.
pub(crate) fn number_end(s: &str, i: i64) -> i64 {
    todo!()
}

/// isSpace reports whether c is a space, tab, carriage return or line
/// feed.
pub(crate) fn is_space(c: u8) -> bool {
    todo!()
}

/// isNameStart reports whether c can start a name: an ASCII letter, "_"
/// (function names such as _WALKGLUE start with it), or a byte of a
/// multi-byte character, so non-ASCII names tokenize as one reference.
pub(crate) fn is_name_start(c: u8) -> bool {
    todo!()
}

/// isNameChar reports whether c can continue a name.
pub(crate) fn is_name_char(c: u8) -> bool {
    todo!()
}
