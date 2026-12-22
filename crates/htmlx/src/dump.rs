use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Dump renders a tree as an indented outline (elements, attributes and
/// quoted text), the form the docx golden files record.
pub fn dump(n: &Node) -> String {
    todo!()
}

/// quote wraps s in double quotes, escaping only backslash, quote and
/// newline, so dumps compare across implementations.
pub(crate) fn quote(s: &str) -> String {
    todo!()
}
