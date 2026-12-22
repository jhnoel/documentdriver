use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Document {
    /// PageContents parses the page's part and returns its tree; it is not
    /// kept, and the part's cached bytes are dropped (Part.Forget) once
    /// parsed. A missing or malformed part is an error the caller turns into
    /// unreadable_target. Chunk D2.
    pub fn page_contents(&self, e: Option<&PageEntry>) -> std::result::Result<ooxml_tree::Document, gostd::Error> {
        todo!()
    }

    /// MasterContents returns the master's parsed contents, parsing on first
    /// use and keeping the tree for later pages. Chunk D2.
    pub fn master_contents(&self, id: u32) -> std::result::Result<ooxml_tree::Document, gostd::Error> {
        todo!()
    }

    /// loadContents parses the part at part with partTree and reports an
    /// error when its root is not local in a Visio main namespace.
    pub(crate) fn load_contents(&self, part: &str, local: &str) -> std::result::Result<ooxml_tree::Document, gostd::Error> {
        todo!()
    }
}
