use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// KindDoc is one finding kind and what it says about a workbook, as
/// `xlsx help hazards` lists it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct KindDoc {
    pub kind: Kind,
    pub doc: String,
}

/// Kinds returns every finding kind with what it means, in the order
/// findings.go declares them. `xlsx help hazards` is generated from it;
/// internal/xlsx/cli's TestHelpHazards fails when a kind of findings.go is
/// missing here.
pub fn kinds() -> Vec<KindDoc> {
    todo!()
}
