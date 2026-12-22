use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// PartRels is the text operations' access to the relationships of a
/// handle's part (it implements text.Rels): reading hyperlink targets,
/// finding or adding an external hyperlink relationship, and pruning
/// relationships nothing refers to. Every change declares the
/// relationships part, so the verifier accepts it.
#[derive(Clone)]
pub struct PartRels {
    pub(crate) w: Rc<Workspace>,
    pub(crate) part: String,
}

impl Handle {
    /// Rels returns the relationships of the handle's part.
    pub fn rels(&self) -> PartRels {
        todo!()
    }
}

impl PartRels {
    /// Color implements text.Ctx: the text operations compare colours as
    /// written, so no displayed value is derived here.
    pub fn color(&self, _arg0: &str, _arg1: impl Into<Option<Node>>) -> Option<String> {
        todo!()
    }

    /// Link returns the target of relationship rid and whether it is
    /// external.
    pub fn link(&self, rid: &str) -> Option<(String, bool)> {
        todo!()
    }

    /// Hyperlink returns the id of an external hyperlink relationship of the
    /// part to target: an existing one with the same target (PowerPoint shares
    /// one relationship among the runs of a link), else a new one with the
    /// next free id and TargetMode External.
    pub fn hyperlink(&self, target: &str) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// Prune removes each relationship in rids that no attribute in the
    /// relationships namespace anywhere in the part refers to any more.
    pub fn prune(&self, rids: &[String]) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
