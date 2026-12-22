use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// rubyGuard refuses a selection of paragraph p (id its address) that
/// overlaps a ruby's text, its annotation or its base, in part or whole,
/// and an insertion point (an empty s) strictly inside one: read shows a
/// ruby as one placeholder whose text cannot be edited, and an edit there
/// would split, drop or misplace it. A point at the ruby's start or end
/// is outside it. The refusal is operation_failed at field, naming the
/// ruby by its placeholder address.
pub(crate) fn ruby_guard(p: Node, id: &str, s: docx_span::Span, field: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// enclosingRuby is the w:ruby that holds leaf inside paragraph p, or nil.
pub(crate) fn enclosing_ruby(leaf: Node, p: Node) -> Option<Node> {
    todo!()
}

/// rubyName is how a refusal names ruby of paragraph p: its placeholder
/// address, <id>/opaque:N, or "in paragraph <id>" when it is not one of
/// the paragraph's current placeholders (inside a deletion).
pub(crate) fn ruby_name(p: Node, id: &str, ruby: Node) -> String {
    todo!()
}
