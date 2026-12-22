use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// frame is an open element of a scan. Namespace bindings live in
/// tree.NSStack, pushed and popped beside these frames by the visitor;
/// the stack is the namespace resolution, these frames are the scan's
/// own per-element state (see internal/xlsx/integrity/scan.go).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Frame {
    pub(crate) local: String,
    pub(crate) main: bool,
    /// this element is inside a subtree the scan ignores
    pub(crate) skipped: bool,
}

/// isText reports whether n carries character data.
pub(crate) fn is_text(n: Node) -> bool {
    todo!()
}

/// textAcc accumulates the character data of one element without a copy
/// when there is a single text node (the common case).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextAcc {
    pub(crate) s: String,
    pub(crate) b: String,
    pub(crate) multi: bool,
    pub(crate) has: bool,
}

impl TextAcc {
    /// reset clears the accumulated text.
    pub(crate) fn reset(&mut self) {
        todo!()
    }

    /// add appends character data to the accumulated text.
    pub(crate) fn add(&mut self, data: &str) {
        todo!()
    }

    /// String returns the accumulated text.
    pub fn string(&mut self) -> String {
        todo!()
    }
}
