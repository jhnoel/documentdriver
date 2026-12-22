use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// StoreAt rewrites the implicit-intersection forms of a formula to their
/// stored forms (chunk K4b): "@" before an operand becomes
/// _xlfn.SINGLE(operand) (the operand's extent as Display's SINGLE rule
/// reads it: a reference, a name, a call, a structured reference, a
/// parenthesised expression or an array constant; anything else is
/// parenthesised), and "@" inside a structured reference becomes
/// "[#This Row]" ("Tbl[@Col]" is "Tbl[[#This Row],[Col]]", "[@[Col 2]]"
/// is "[[#This Row],[Col 2]]", "Tbl[@]" is "Tbl[#This Row]"). Every other
/// byte is copied. The error is a *Refusal ("@" with no operand).
pub fn store_at(s: &str) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// storeAtStruct reverses Display's leading this-row shorthand only.
pub(crate) fn store_at_struct(text: &str) -> String {
    todo!()
}
