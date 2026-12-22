use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SameReferences reports whether formula texts a and b differ at most
/// in how their sheet prefixes are spelt: both lex into the same tokens,
/// equal byte for byte except Ref, Name and Func tokens whose prefixes
/// name the same sheets of this workbook (quoted or not, a 3-D span
/// quoted whole or apart) before the same rest. With fold, sheet names
/// are compared ignoring case (strings.EqualFold, as Rename matches
/// them); without it, exactly. A prefix into another workbook must match
/// byte for byte. sheet.rename uses it to keep the input's spelling of a
/// formula that a plan's renames leave naming what it named.
pub fn same_references(a: &str, b: &str, fold: bool) -> bool {
    todo!()
}

/// samePrefixed reports whether two qualified token texts name the same
/// sheets (sameSheet) of this workbook before the same rest.
pub(crate) fn same_prefixed(x: &str, y: &str, fold: bool) -> bool {
    todo!()
}

/// sameSheet compares two sheet names, ignoring case with fold.
pub(crate) fn same_sheet(x: &str, y: &str, fold: bool) -> bool {
    todo!()
}
