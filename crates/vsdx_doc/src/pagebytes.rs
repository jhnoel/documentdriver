use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Document {
    /// PageBytes returns the page part's original bytes as a string, and
    /// drops the part's cached bytes (Part.Forget as PageContents does) so
    /// a caller that visits pages one at a time holds one page's bytes at a
    /// time. The returned string stays valid after the part is forgotten.
    /// A page with no part, or a part with no original bytes, is an error
    /// the caller turns into unreadable_target. Chunk RM2.
    pub fn page_bytes(&self, e: Option<&PageEntry>) -> std::result::Result<String, gostd::Error> {
        todo!()
    }
}
