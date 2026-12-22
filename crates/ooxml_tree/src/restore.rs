use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Node {
    /// OriginalAttr returns the decoded value of attribute qname as element
    /// n's start tag held it when n was parsed, and false when n was built in
    /// code or its parsed start tag had no such attribute. Later changes to
    /// n's attributes do not affect it.
    pub fn original_attr(self, qname: &str) -> Option<String> {
        todo!()
    }

    /// originalAttr returns attribute qname of parsed element n's start tag as
    /// parsed, and the names of the attributes before it there; ok is false
    /// when n was built in code or the tag had no such attribute.
    pub(crate) fn original_attr_(self, qname: &str) -> Option<(Attr, Vec<String>)> {
        todo!()
    }

    /// RestoreAttr puts attribute qname of parsed element n back as its start
    /// tag held it when parsed: the raw value with its references, the quote,
    /// the whitespace before the name and around "=", and its place after the
    /// attributes that preceded it then and are still there. It removes the
    /// attribute when the parsed tag had none. Once every attribute is back,
    /// the start tag is written byte for byte as parsed. It reports false,
    /// changing nothing, for an element built in code, which has no parsed
    /// tag to restore from.
    pub fn restore_attr(self, qname: &str) -> bool {
        todo!()
    }
}
