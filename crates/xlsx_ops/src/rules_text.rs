use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// text.replace's rules (designer-owned).
// PORT: the Go variable textReplaceRules (rules_text.go:4); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn text_replace_rules() -> Vec<Rule> {
    todo!()
}
