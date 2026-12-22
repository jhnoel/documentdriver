use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MasterEntry is one Master of masters.xml in stored order.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash)]
pub struct MasterEntry {
    pub id: u32,
    pub name: String,
    pub name_u: String,
    pub unique_id: String,
    pub base_id: String,
    pub hidden: bool,
    pub part: String,
    /// PageSheet is the Master's PageSheet in masters.xml (nil when
    /// the Master stores none): the frame a master is shown in, its
    /// PageWidth and PageHeight giving the page height (chunk NW).
    pub page_sheet: Option<Node>,
}

impl Document {
    /// readMasters parses masters.xml into entries, in stored order, as
    /// readPages does for pages (two masters sharing an ID are both kept;
    /// an entry whose ID does not parse is left out with a note, and a
    /// missing or malformed masters part is a note, not an error). A
    /// document with no masters relationship has no masters and no note.
    /// Chunk D1.
    pub(crate) fn read_masters(&self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
