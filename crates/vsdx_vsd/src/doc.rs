use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNotImplemented is returned by a function of the skeleton whose
    /// chunk has not landed yet (.worktrees/vsdx-work/chunks.md).
    pub fn err_not_implemented = "vsdx: not implemented yet"
}
