use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// RawSetAttr sets an attribute on every element a selector matches in one
    /// part (see tree.Document.Select). It backs the debug command and is
    /// explicitly unsafe: it bypasses the property codecs and mc branches. It
    /// still declares its write set exactly: the part, and in a part with a
    /// shape tree the nearest enclosing unit of each matched element (the
    /// object, container or slide root whose own bytes change), so the
    /// verifier holds it to the elements it matched (core.Workspace.RawSetAttr
    /// over the slide units). It returns the number of elements changed.
    pub fn raw_set_attr(&self, part: &str, selector: &str, attr: &str, value: &str) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }
}
