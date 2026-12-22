use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// frame is an open element of a scan: its local name and whether the
/// scan ignores its subtree. Namespace bindings live in tree.NSStack,
/// pushed and popped beside these frames by the visitor.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Frame {
    pub(crate) local: String,
    /// this element started a subtree the scan ignores
    pub(crate) skipped: bool,
}

/// utf16Len is the length of s in UTF-16 code units, Excel's character
/// count.
pub(crate) fn utf16_len(s: &str) -> i64 {
    todo!()
}

/// isText reports whether n is character data.
pub(crate) fn is_text(n: Node) -> bool {
    todo!()
}
