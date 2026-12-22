use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

impl Document {
    /// Bytes serialises the document. An unmodified document is returned as the
    /// exact bytes it was parsed from.
    pub fn bytes(self) -> Vec<u8> {
        todo!()
    }
}

impl Node {
    /// Bytes serialises the subtree rooted at n. Unmodified nodes are copied
    /// from their original bytes.
    pub fn bytes(self) -> Vec<u8> {
        todo!()
    }

    /// writeTo writes node n's serialisation to buf.
    pub(crate) fn write_to(self, buf: &mut Vec<u8>) {
        todo!()
    }

    /// writeElement writes element n's tag, children and end tag to buf.
    pub(crate) fn write_element(self, buf: &mut Vec<u8>) {
        todo!()
    }

    /// StartTag returns an element's start tag exactly as it will be written:
    /// "<p:sp>", or the whole "<a:off .../>" for an element written in the
    /// empty form. It returns nil for other kinds of node.
    pub fn start_tag(self) -> Vec<u8> {
        todo!()
    }

    /// EndTag returns an element's end tag exactly as it will be written, or
    /// nil when the element is written in the empty form.
    pub fn end_tag(self) -> Vec<u8> {
        todo!()
    }

    /// StartTagModified reports whether the start tag as it will be written
    /// differs from the one parsed. Unlike Modified, it compares bytes, so a
    /// value set and then set back reports false. A node built in code always
    /// reports true.
    pub fn start_tag_modified(self) -> bool {
        todo!()
    }

    /// writeStartTag rebuilds the start tag from its parts: each attribute keeps
    /// its leading whitespace, "=" spacing, quote and raw value.
    pub(crate) fn write_start_tag(self, buf: &mut Vec<u8>, empty: bool) {
        todo!()
    }

    /// StartTagWithout returns the start tag as StartTag does, with every
    /// attribute whose qualified name skip reports true left out together with
    /// its leading whitespace. The verifier compares start tags this way when a
    /// plan declared that some attributes may change. When skip leaves out
    /// nothing it equals StartTag.
    pub fn start_tag_without(self, skip: &mut dyn FnMut(&str) -> bool) -> Vec<u8> {
        todo!()
    }
}
