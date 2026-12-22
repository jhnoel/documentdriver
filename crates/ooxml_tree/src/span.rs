use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Node {
    /// AttrSpan returns the byte span of attribute qname's raw value (between
    /// its quotes) in the source n was parsed or scanned from; the quote is
    /// src[start-1]. ok is false when n has no such attribute, was built in
    /// code, or its attributes changed since it was read. It does not
    /// allocate. In a Visitor it is valid in Start and End.
    ///
    /// It derives the span from the eq1 offset scanAttr already records (the
    /// opening quote); no field is added to attr or Node.
    pub fn attr_span(self, qname: &str) -> Option<(i64, i64)> {
        todo!()
    }
}
