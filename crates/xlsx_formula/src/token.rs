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
    Bool = 4,
    Error = 5,
    Ref = 6,
    Name = 7,
    Func = 8,
    StructRef = 9,
    Op = 10,
    Comma = 11,
    Semicolon = 12,
    LParen = 13,
    RParen = 14,
    LBrace = 15,
    RBrace = 16,
    Hash = 17,
    At = 18,
}

// PORT: the Go variable kindNames (token.go:59); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn kind_names() -> [String; 19] {
    todo!()
}

impl Kind {
    /// String names the kind.
    pub fn string(self) -> String {
        todo!()
    }
}

/// Token is one lexed token: its kind, its text (a substring of the input)
/// and the byte offset where it starts.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token {
    pub kind: Kind,
    pub text: String,
    pub pos: i64,
}

/// Join concatenates the token texts: for the tokens of Lex(s) it is s.
pub fn join(toks: &[Token]) -> String {
    todo!()
}

/// errorLiterals are the error constants a formula may contain: the seven
/// of ECMA-376 Part 1 §18.17.2 (formula grammar, error-constant) and
/// #GETTING_DATA, which [MS-XLSX] §2.2.2 adds.
pub(crate) static ERROR_LITERALS: [&'static str; 8] = ["#NULL!", "#DIV/0!", "#VALUE!", "#REF!", "#NAME?", "#NUM!", "#N/A", "#GETTING_DATA"];

/// PrefixFuture marks a function newer than the 2007 file format.
pub const PREFIX_FUTURE: &str = "_xlfn.";

/// PrefixWorksheet follows PrefixFuture for functions that exist only
/// on worksheets (_xlfn._xlws.SORT).
pub const PREFIX_WORKSHEET: &str = "_xlfn._xlws.";

/// PrefixParam marks a LAMBDA or LET parameter name.
pub const PREFIX_PARAM: &str = "_xlpm.";

/// SplitPrefix splits a Func or Name token's text into its stored prefix
/// (PrefixWorksheet, PrefixFuture, PrefixParam, or "") and the rest,
/// ignoring case.
pub fn split_prefix(name: &str) -> (String, String) {
    todo!()
}
