use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

// PORT: Go func init here.

/// checkHTML is the extra rule that parses an op's html field: it
/// applies to text.set and to object.add, the ops that carry html, and
/// reports the grammar fault's message and path field.
pub(crate) fn check_html_(s: &dyn Spec) -> Option<(String, String)> {
    todo!()
}
