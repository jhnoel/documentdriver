use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

// PORT: the Go variable presetTable (presets_table.go:5); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn preset_table() -> std::collections::BTreeMap<String, Rc<PresetDef>> {
    todo!()
}
