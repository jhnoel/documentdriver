use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PageEntry is one Page of pages.xml in stored order: its ID, names,
/// background flags, its PageSheet node (in the pages.xml tree) and the
/// part its Rel points at ("" with a note when the Rel does not resolve).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct PageEntry {
    pub id: u32,
    pub name: String,
    pub name_u: String,
    pub background: bool,
    pub back_page: u32,
    pub has_back: bool,
    pub page_sheet: Option<Node>,
    pub part: String,
}

impl Document {
    /// readPages parses pages.xml (found through the document part's pages
    /// relationship) into entries, in stored order. Two pages sharing an ID
    /// are both kept (Page returns the first; the second is addressed with
    /// its occurrence, page5~2); an entry whose ID does not parse is left
    /// out with a note. A missing or malformed pages part is a note, not an
    /// error. Chunk D1.
    pub(crate) fn read_pages(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
