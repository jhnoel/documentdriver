use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Env {
    /// inInput reports whether element n of part was parsed from the part's
    /// input bytes: false for one this plan made (placed new, parsed from a
    /// fragment or copied).
    pub(crate) fn in_input(&self, part: &str, n: Node) -> std::result::Result<bool, gostd::Error> {
        todo!()
    }

    /// dropMadeEmpty removes element n of part, through h, when this plan
    /// made it and it is left with neither attributes nor content (the
    /// w:pPr made to hold a section break that was removed again), so that
    /// making something and removing it leaves the document as it was. An
    /// element the input had stays, empty or not.
    pub(crate) fn drop_made_empty(&self, part: &str, h: &ooxml_edit::Handle, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
