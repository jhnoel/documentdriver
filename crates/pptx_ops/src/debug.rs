use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DebugSetAttr sets an attribute on every element a selector matches in
/// one part. It backs `pptx debug set-attr` and is explicitly unsafe, like
/// xml.set: it bypasses the property codecs, but it is still atomic,
/// declares exactly the objects it changes, and is checked like any other
/// operation.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct DebugSetAttr {
    /// part name, such as /ppt/slides/slide1.xml
    pub part: String,
    /// see tree.Document.Select
    pub selector: String,
    /// qualified attribute name
    pub attr: String,
    pub value: String,
    /// Matched is the number of elements changed, set by a successful run.
    pub matched: i64,
}

impl Op for DebugSetAttr {
    fn name(&mut self) -> String {
        todo!() // PORT: call the method of the same name
    }
    fn apply(&mut self, _arg0: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

impl DebugSetAttr {
    /// Name implements Op.
    pub fn name(&self) -> String {
        todo!()
    }

    /// apply sets the attribute on every matched element and records the match count.
    pub(crate) fn apply(&mut self, t: &Rc<Tx>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
