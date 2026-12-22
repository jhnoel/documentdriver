use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// errAffected stops the scan of LeavesAlone at the first text that
    /// names the target.
    pub(crate) fn err_affected = "edit: a text names the target"
}

impl Workspace {
    /// LeavesAlone reports whether an op that adjusts references on every
    /// other worksheet may pass over worksheet name, which Sheet refused
    /// with err: err is *Unreadable, and the part is missing or is
    /// well-formed XML in which no element's text and no attribute value is
    /// one that affects reports true for (affects says whether a formula
    /// text names the op's target; the texts tested are a superset of the
    /// sheet's formulas, so a refusal errs towards safety). A defect on a
    /// sheet the op does not need to change never blocks it (contract §10);
    /// a sheet that may hold a reference to adjust still does. The part is
    /// read with tree.ScanString, no tree, and forgotten after.
    pub fn leaves_alone(&self, name: &str, err: &gostd::Error, affects: Rc<dyn Fn(&str) -> bool>) -> bool {
        todo!()
    }
}

/// textVisitor tests each attribute value and the text of each element
/// (its text and CDATA between tags, joined) with affects.
#[derive(Clone)]
pub(crate) struct TextVisitor {
    pub(crate) affects: Rc<dyn Fn(&str) -> bool>,
    pub(crate) text: String,
}

impl ooxml_tree::Visitor for TextVisitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl TextVisitor {
    /// flush tests the text gathered since the last tag and clears it.
    pub(crate) fn flush(&mut self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Start tests the text before the tag and each attribute value.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End tests the text before the end tag.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf gathers text and CDATA; Data is "" for other leaves.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
