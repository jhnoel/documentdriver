use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Display converts a formula as a workbook stores it (no leading "=") to
/// the form Excel shows the user. It is total: it never panics, and it
/// returns the input unchanged when the formula cannot be lexed cleanly
/// or does not validate (Validate).
///
/// The rewrites, all built on the tokens of Lex:
///
///   - The stored function prefixes "_xlfn._xlws.", "_xlfn." and "_xlws."
///     are stripped from function names, and "_xlpm." from LAMBDA and LET
///     parameter names, wherever those appear. Matching ignores case; the
///     rest of the name keeps its case.
///   - ANCHORARRAY with one reference argument becomes that reference
///     followed by the spill operator "#": "_xlfn.ANCHORARRAY(A1)" is
///     "A1#".
///   - SINGLE (stored as "_xlfn.SINGLE") with one argument becomes the
///     implicit-intersection operator "@" before the argument, which is
///     parenthesised unless it is already a self-contained operand: a
///     reference, a name, a function call, a structured reference, a
///     parenthesised expression or an array constant.
///   - A table reference's "#This Row" item is written "@":
///     "Tbl[[#This Row],[Col]]" is "Tbl[@Col]",
///     "[[#This Row],[Col 2]]" is "[@[Col 2]]" (the brackets stay when
///     the column name needs them), and "Tbl[#This Row]" is "Tbl[@]".
///
/// Everything else — strings, whitespace and case — is byte-identical.
/// Display is idempotent: Display(Display(s)) == Display(s).
pub fn display(stored: &str) -> String {
    todo!()
}

/// displayWithCounts is Display that also reports how many times each
/// rewrite fired, for the corpus test.
pub(crate) fn display_with_counts(stored: &str) -> (String, std::collections::BTreeMap<String, i64>) {
    todo!()
}

/// functionPrefixes are the stored function-name prefixes Display strips,
/// longest first so "_xlfn._xlws." wins over "_xlfn." and "_xlws.".
pub(crate) static FUNCTION_PREFIXES: [&'static str; 3] = ["_xlfn._xlws.", "_xlfn.", "_xlws."];

/// stripFuncPrefix strips the stored function prefixes, ignoring case:
/// all of them, so that a repeated one ("_xlfn._xlfn.X", which no file
/// Excel wrote has) leaves nothing for a second Display to strip. A
/// prefix is kept when what follows it does not start a name
/// ("_xlfn.0X"): stripped, it would lex as other tokens.
pub(crate) fn strip_func_prefix(name: &str) -> String {
    todo!()
}

/// stripParamPrefix strips the LAMBDA/LET parameter prefix, ignoring case,
/// repeated ones too (as stripFuncPrefix).
pub(crate) fn strip_param_prefix(name: &str) -> String {
    todo!()
}

/// startsName reports whether s starts with a character a name may start
/// with.
pub(crate) fn starts_name(s: &str) -> bool {
    todo!()
}

/// disp renders a token slice, rewriting as it goes. Its fields are all
/// set before use; changed reports whether any token differs from its
/// input text, and counts tallies the rewrites.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Disp {
    pub(crate) toks: Vec<Token>,
    pub(crate) i: i64,
    pub(crate) b: String,
    pub(crate) changed: bool,
    pub(crate) counts: std::collections::BTreeMap<String, i64>,
}

impl Disp {
    /// count records one rewrite of kind key in d.counts, when present.
    pub(crate) fn count(&mut self, key: &str) {
        todo!()
    }

    /// run renders the remaining tokens into d.b.
    pub(crate) fn run(&mut self) {
        todo!()
    }

    /// step renders one token (or one whole ANCHORARRAY/SINGLE call).
    pub(crate) fn step(&mut self) {
        todo!()
    }

    /// funcTok renders a function token, rewriting ANCHORARRAY and SINGLE
    /// calls of the right shape and stripping the stored prefix otherwise.
    pub(crate) fn func_tok(&mut self) {
        todo!()
    }

    /// renderSlice renders a token slice on its own, sharing d.counts so the
    /// rewrites inside a SINGLE argument are tallied too.
    pub(crate) fn render_slice(&self, toks: &[Token]) -> String {
        todo!()
    }
}

/// singleArg reports whether toks holds exactly one function argument: it
/// is not empty and has no top-level comma.
pub(crate) fn single_arg(toks: &[Token]) -> bool {
    todo!()
}

/// closesAt returns the index of the bracket matching the LParen or LBrace
/// at i, or -1. It counts only that bracket's kind.
pub(crate) fn closes_at(toks: &[Token], i: i64) -> i64 {
    todo!()
}

/// selfContained reports whether the argument needs no parentheses after
/// "@": a single reference, name or structured reference, a function call,
/// a parenthesised expression or an array constant.
pub(crate) fn self_contained(toks: &[Token]) -> bool {
    todo!()
}

/// isRefArg reports whether t is a reference token that ANCHORARRAY may
/// turn into "t#": a real reference, not #REF!.
pub(crate) fn is_ref_arg(t: &Token) -> bool {
    todo!()
}

/// displayStructRef rewrites a table reference's "#This Row" item to the
/// "@" display form.
pub(crate) fn display_struct_ref(text: &str) -> String {
    todo!()
}

/// isSimpleColumnItem reports whether inner is a single bracketed column
/// whose name needs no brackets after "@": "[Col]" is simple, "[Col 2]"
/// is not.
pub(crate) fn is_simple_column_item(inner: &str) -> bool {
    todo!()
}

/// simpleColumnName reports whether s is a bare defined-name-shaped
/// identifier (letters, digits, "_", "\", "." and "?").
pub(crate) fn simple_column_name(s: &str) -> bool {
    todo!()
}

/// indexFold returns the index of the first occurrence of sub in s,
/// ignoring case, or -1.
pub(crate) fn index_fold(s: &str, sub: &str) -> i64 {
    todo!()
}
