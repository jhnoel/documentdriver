use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Finding is one error kind: the part it was found in (a zip entry name,
/// "" for the package as a whole) and a message without positions.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Finding {
    pub part: String,
    pub message: String,
}

/// compareFindings orders findings by part then message.
pub(crate) fn compare_findings(a: &Finding, b: &Finding) -> i64 {
    todo!()
}

/// Instance is one occurrence of an error kind, located: the elements of
/// its part it is about, by their position in the part's elements in
/// document order (the root element is 0). A fault of one element (a
/// schema fault, a dangling reference) names that element; a fault of
/// several (a duplicate id, a range without its end) names each one
/// involved; a fault of a story or table names the nearest element that
/// holds it. Nodes is empty for a fault of a part as a whole (it does not
/// parse, it has no content type) or of the package.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Instance {
    pub finding: Finding,
    pub nodes: Vec<i64>,
}

/// Findings counts the error kinds of one package and keeps each
/// occurrence with its location. The zero value is empty and ready to use.
#[derive(Clone, Default)]
pub struct Findings {
    pub(crate) counts: RefCell<std::collections::BTreeMap<Finding, i64>>,
    pub(crate) instances: RefCell<Vec<Instance>>,
    /// docs are the parsed parts the instances index into, kept by check
    /// for the gate's attribution (GateEdit); nil for findings built by
    /// hand.
    pub(crate) docs: RefCell<std::collections::BTreeMap<String, Rc<Document>>>,
}

impl Findings {
    /// Add records one occurrence of the error kind (part, message), located
    /// at the elements with document-order positions nodes (none: the part as
    /// a whole).
    pub fn add(&self, part: &str, message: &str, nodes: &[i64]) {
        todo!()
    }

    /// addAt records an occurrence located at elements els.
    pub(crate) fn add_at(&self, part: &str, message: &str, els: &[Rc<Element>]) {
        todo!()
    }

    /// Kinds returns the error kinds, ordered by part, then message.
    pub fn kinds(&self) -> Vec<Finding> {
        todo!()
    }

    /// Instances returns every occurrence, located, in the order found.
    pub fn instances(&self) -> Vec<Instance> {
        todo!()
    }

    /// Count returns how often the error kind k occurs.
    pub fn count(&self, k: &Finding) -> i64 {
        todo!()
    }

    /// Has reports whether the error kind k occurs.
    pub fn has(&self, k: &Finding) -> bool {
        todo!()
    }

    /// Len returns the number of distinct error kinds.
    pub fn len(&self) -> i64 {
        todo!()
    }

    /// Empty reports whether there are no findings.
    pub fn empty(&self) -> bool {
        todo!()
    }

    /// Messages returns the messages of the error kinds in Kinds order, a
    /// message once per part it occurs in.
    pub fn messages(&self) -> Vec<String> {
        todo!()
    }
}
