use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Simple maps s to its simple case fold for `find --ignore-case` (approved
/// shape: simple Unicode case folding, no locale tailoring): every rune is
/// replaced by the smallest rune of its unicode.SimpleFold orbit, so two
/// strings are equal under strings.EqualFold exactly when their Simple folds are
/// equal, and Contains(Simple(text), Simple(query)) is a case-insensitive
/// substring test. Invalid UTF-8 bytes are kept as they are (they match
/// only themselves). Simple returns s itself when nothing changes, so an
/// all-lowercase ASCII text costs no allocation.
///
/// Simple folding is one rune to one rune: "ß" does not match "ss", and
/// the Turkish dotless i folds only with itself.
pub fn simple(s: &str) -> String {
    todo!()
}

/// foldRune is the canonical member of r's SimpleFold orbit: the
/// lower-case ASCII letter when the orbit holds an ASCII letter (so the
/// Kelvin sign and the long s land with k and s, as Simple's ASCII fast path
/// lowers), else the orbit's smallest rune.
pub(crate) fn fold_rune(r: char) -> char {
    todo!()
}
