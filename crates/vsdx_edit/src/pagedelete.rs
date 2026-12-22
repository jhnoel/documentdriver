use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Workspace {
    /// DeletePage deletes a page: its pages.xml entry, its part, the part's
    /// Override and the pages relationship that points at it. It refuses a
    /// page another page uses as BackPage, and the last foreground page.
    /// Chunk PGD.
    pub fn delete_page(&self, page: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
