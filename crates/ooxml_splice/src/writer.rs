use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Writer builds replacement content for a Patch: elements, attributes
/// and text, escaped as it goes, so new bytes come from one escaper.
/// Names are checked as XML qualified names and values as XML
/// characters; the first fault is kept and returned by String. Whether
/// each prefix is bound where the content lands is for Check, which
/// knows the scope.
#[derive(Clone, Debug, Default)]
pub struct Writer {
    pub(crate) b: String,
    /// names of the open elements
    pub(crate) open: Vec<String>,
    /// inTag is set while the newest element's start tag is unclosed
    /// (attributes may follow).
    pub(crate) in_tag: bool,
    pub(crate) err: Option<gostd::Error>,
}

impl Writer {
    /// Start opens element qname.
    pub fn start(&mut self, qname: &str) {
        todo!()
    }

    /// Attr adds attribute qname="value" to the element just opened; it must
    /// come before the element's content.
    pub fn attr(&mut self, qname: &str, value: &str) {
        todo!()
    }

    /// Text adds character data.
    pub fn text(&mut self, s: &str) {
        todo!()
    }

    /// End closes the innermost open element: as an empty-element tag when it
    /// has no content.
    pub fn end(&mut self) {
        todo!()
    }

    /// closeTag ends the pending start tag if attributes may still follow.
    pub(crate) fn close_tag(&mut self) {
        todo!()
    }

    /// String returns the content written, or the first fault: a bad name or
    /// character, or an element left open.
    pub fn string(&mut self) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// Reset empties the writer for reuse.
    pub fn reset(&mut self) {
        todo!()
    }
}
