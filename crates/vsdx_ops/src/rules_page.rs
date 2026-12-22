use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

// PORT: Go func init here.

/// checkPageAddTogether is the extra rule that at and position go
/// together on page.add: it applies to page.add, and reports the pair
/// as one fault at the operation when exactly one of them is set.
pub(crate) fn check_page_add_together(s: &dyn Spec) -> Option<(String, String)> {
    todo!()
}
