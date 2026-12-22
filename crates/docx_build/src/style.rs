use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// AddStyle places a custom Word style, sharing the paragraph and
/// run property writers with HTML input. The style has no implicit base.
pub fn add_style(h: &ooxml_edit::Handle, id: &str, kind: &str, base: Option<&String>, css: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}
