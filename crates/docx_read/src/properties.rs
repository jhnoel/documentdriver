use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// properties returns the document's core properties as read shows them
/// (only the properties the part holds; {} when it has none), noting on
/// pkg what could not be read.
pub(crate) fn properties(pkg: &docx_model::Package) -> std::collections::BTreeMap<String, Rc<dyn std::any::Any>> {
    todo!()
}
