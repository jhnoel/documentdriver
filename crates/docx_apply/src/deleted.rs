use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// inputSections returns the handles of the sections of d that a body
/// paragraph ends ("section:<paraId>", as read shows them): the
/// boundaries the input had, before the plan.
pub(crate) fn input_sections(d: &docx_model::Document) -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// inputRemoved returns the addresses the operations deleted through
/// their fields (removed, in operation order) as deleted lists them
/// (docs/contract.md §4: what the input had, each once): a section
/// boundary the input did not have (an earlier operation added it) is
/// left out, and one removed again after being added back is listed
/// once. Other addresses are kept as reported.
pub(crate) fn input_removed(removed: &[String], sections: &std::collections::BTreeMap<String, bool>) -> Vec<String> {
    todo!()
}
