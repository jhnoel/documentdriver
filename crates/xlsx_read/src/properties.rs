use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// properties returns the workbook's core properties by key (only those
/// docProps/core.xml holds), adding a NotePart note for what cannot be
/// read.
pub(crate) fn properties(b: &Book) -> std::collections::BTreeMap<String, String> {
    todo!()
}
