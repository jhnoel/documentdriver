use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// UnreadablePartError is a part an edit needs that parses but is not
/// what its relationship says (a notes part without its w:footnotes or
/// w:endnotes root): the operation's target is unreadable (contract
/// section 10). Explain says so in words for the contract's errors.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnreadablePartError {
    /// Part is the part name, with its leading slash.
    pub part: String,
    /// Why says what is wrong with it.
    pub why: String,
}

impl gostd::ErrorValue for UnreadablePartError {
    fn message(&self) -> String {
        todo!()
    }
    fn explain(&self) -> Option<String> {
        todo!()
    }
}
