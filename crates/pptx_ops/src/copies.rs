use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Tx {
    /// ObjectCopies returns, for slide (an address such as slide3), every
    /// object the plan created there that is still on the slide, its address
    /// (slide3/s1001) mapped to the address of the object on the same slide
    /// it was copied from, or to "" when it is not a copy of one
    /// (edit.Workspace.CreatedObjects). On a slide slide.duplicate made,
    /// that source is an object of the copy, which SlideCopies maps on to
    /// its own source.
    pub fn object_copies(&self, slide: &str) -> std::result::Result<std::collections::BTreeMap<String, String>, gostd::Error> {
        todo!()
    }
}

/// SlideCopy is a slide slide.duplicate made that is still in the deck:
/// its address, and the slide id (p:sldId@id) by which the input's
/// slide list names the slide it was copied from, followed through
/// copies of copies.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SlideCopy {
    pub slide: String,
    pub source_id: String,
}

impl Tx {
    /// SlideCopies returns the slides slide.duplicate made that are still in
    /// the slide list, in list order, each with its input source's slide
    /// id: the edit core's provenance of the copied p:sldId entry. The id is
    /// the input's, so the caller resolves it against the input deck, where
    /// the source still is even if a later operation deleted it (a detached
    /// entry no longer resolves its r:id prefix). An entry whose source has
    /// no id is left out.
    pub fn slide_copies(&self) -> std::result::Result<Vec<SlideCopy>, gostd::Error> {
        todo!()
    }
}
