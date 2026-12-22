use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Scope is what create builds and what it refuses, for `docx help create`
/// (the command's help is its introduction followed by Scope). TestScope
/// builds every family it lists and checks every refusal path it lists.
pub fn scope() -> String {
    todo!()
}
