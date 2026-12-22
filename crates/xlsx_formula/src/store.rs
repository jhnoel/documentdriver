use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Store converts a formula as Excel shows it and a plan writes it (no
/// leading "=") to the form a workbook stores (chunk K4a, this file: the
/// prefixes and Spills; StoreAt, store_at.go, chunk K4b, does "@" and
/// "[#This Row]" and Store calls it last). It is Display's inverse on
/// what Display produces, and like Display it rewrites only tokens and
/// copies every other byte:
///
///   - a function the corpus table knows with a stored prefix
///     (LookupFunction: Prefix PrefixFuture or PrefixWorksheet) gets it,
///     whatever case it is written in; a name already prefixed keeps its
///     prefix. Functions the table does not know are written as given
///     (an open question: Microsoft's published list of future functions
///     is not in the table yet).
///   - LAMBDA and LET parameter names get PrefixParam.
///   - the implicit-intersection operator "@" before an operand becomes
///     _xlfn.SINGLE(operand); "@" inside a structured reference
///     ("Tbl[@Col]", "[@[Col 2]]", "Tbl[@]") becomes "[#This Row]"
///     ("Tbl[[#This Row],[Col]]").
///   - the spill operator "A1#" is refused: it reads a dynamic array,
///     which v1 does not write (decision 8).
///
/// The result lexes and is Validate's input; Display(Store(s)) == s for
/// every s Store accepts that Display could have produced. The error is a
/// *Refusal (a formula that does not lex cleanly, a spill operator).
pub fn store(display: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// Spills returns the first function in the stored formula that
/// IsDynamicArray says spills on its own, and whether there is one:
/// writes refuse such a formula (decision 8). It looks at Func tokens
/// only, so a string literal "SEQUENCE(" is not a call.
pub fn spills(stored: &str) -> Option<String> {
    todo!()
}
