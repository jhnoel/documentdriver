use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// shareCellProperties interns repeated cell properties and row layouts in first
/// occurrence order. Encode sorts keys and preserves empty objects and strings.
pub(crate) fn share_cell_properties(value: &mut std::collections::BTreeMap<String, Rc<dyn std::any::Any>>) -> std::result::Result<(), gostd::Error> {
    todo!()
}
