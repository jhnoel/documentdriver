use gostd::strings;

/// Kind is the class of a token.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    /// Invalid is text the lexer cannot classify: an unterminated string,
    /// quoted name or bracket, a quoted name with no "!", or a stray
    /// character. Validate refuses it.
    #[default]
    Invalid = 0,
    /// Space is a run of spaces, tabs, carriage returns and line feeds:
    /// padding, or the intersection operator between two operands.
    Space = 1,
    /// Number is a numeric literal (1, 1.5, .5, 1E5, 1.5e-3); a sign is an
    /// Op.
    Number = 2,
    /// String is a double-quoted literal with "" for a quote.
    String = 3,
    /// Bool is TRUE or FALSE not followed by "(".
    Bool = 4,
    /// Error is an error literal such as #REF! or #N/A.
    Error = 5,
    /// Ref is a cell, area, whole-row or whole-column reference, or #REF!
    /// after a sheet prefix, with an optional prefix: a workbook "[n]", a
    /// sheet, a 3-D sheet span "First:Last", quoted or bare, and "!".
    Ref = 6,
    /// Name is a defined name, a LAMBDA or LET parameter ("_xlpm.x"), or a
    /// sheet- or workbook-qualified name ("Sheet1!Rate", "[1]!Rate").
    Name = 7,
    /// Func is a function name, prefix included ("SUM", "_xlfn.XLOOKUP",
    /// "_xlfn._xlws.SORT", "ANCHORARRAY"); its "(" is the next token.
    Func = 8,
    /// StructRef is a table reference: a table name and its bracketed
    /// specifier ("Sales[[#This Row],[Qty]]"), or a bare bracketed one.
    StructRef = 9,
    /// Op is an operator: + - * / ^ & = <> < <= > >= % and the range
    /// operator ":".
    Op = 10,
    /// Comma separates arguments, array columns and union operands.
    Comma = 11,
    /// Semicolon separates array rows.
    Semicolon = 12,
    /// LParen, RParen, LBrace and RBrace are the brackets.
    LParen = 13,
    RParen = 14,
    LBrace = 15,
    RBrace = 16,
    /// Hash is "#" that starts no error literal: the display form of the
    /// spill operator, stored as ANCHORARRAY.
    Hash = 17,
    /// At is "@": the display form of implicit intersection, stored as
    /// _xlfn.SINGLE.
    At = 18,
}

pub(crate) static KIND_NAMES: [&str; 19] = [
    "invalid",
    "space",
    "number",
    "string",
    "bool",
    "error",
    "ref",
    "name",
    "func",
    "structref",
    "op",
    "comma",
    "semicolon",
    "lparen",
    "rparen",
    "lbrace",
    "rbrace",
    "hash",
    "at",
];

impl Kind {
    /// String names the kind.
    pub fn string(self) -> &'static str {
        KIND_NAMES[self as usize]
    }
}

/// Token is one lexed token: its kind, its text (a substring of the input)
/// and the byte offset where it starts.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token<'a> {
    pub kind: Kind,
    pub text: &'a str,
    pub pos: i64,
}

/// Join concatenates the token texts: for the tokens of Lex(s) it is s.
pub fn join(toks: &[Token]) -> String {
    let mut b = String::with_capacity(toks.iter().map(|t| t.text.len()).sum());
    b.extend(toks.iter().map(|t| t.text));
    b
}

/// errorLiterals are the error constants a formula may contain: the seven
/// of ECMA-376 Part 1 §18.17.2 (formula grammar, error-constant) and
/// #GETTING_DATA, which [MS-XLSX] §2.2.2 adds.
pub(crate) static ERROR_LITERALS: [&str; 8] = [
    "#NULL!",
    "#DIV/0!",
    "#VALUE!",
    "#REF!",
    "#NAME?",
    "#NUM!",
    "#N/A",
    "#GETTING_DATA",
];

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
pub fn split_prefix(name: &str) -> (&str, &str) {
    for p in [PREFIX_WORKSHEET, PREFIX_FUTURE, PREFIX_PARAM] {
        if let Some(head) = name.get(..p.len())
            && name.len() > p.len()
            && strings::equal_fold(head, p)
        {
            return (head, &name[p.len()..]);
        }
    }
    ("", name)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn splits_prefixes() {
        for (s, want) in [
            ("_xlfn._xlws.SORT", (PREFIX_WORKSHEET, "SORT")),
            ("_xlfn.XLOOKUP", (PREFIX_FUTURE, "XLOOKUP")),
            ("_xlpm.x", (PREFIX_PARAM, "x")),
            ("SUM", ("", "SUM")),
            ("_xlfn.", ("", "_xlfn.")),
        ] {
            assert_eq!(split_prefix(s), want);
        }
    }
}
