use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Units returns the units of a document read with --kind document in
/// the markup view lists besides paragraphs, with cell properties inline: "tables",
/// "sections" and, when there are threads, "comments". The edit result
/// reads its changed units with it from the models apply already holds,
/// rather than reading the whole document twice.
pub fn units(st: &docx_model::Document) -> std::collections::BTreeMap<String, Rc<dyn std::any::Any>> {
    todo!()
}
