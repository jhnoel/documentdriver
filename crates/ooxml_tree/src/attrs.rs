use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// attr is one attribute as written: quote and raw, the value between the
/// quotes exactly as written (references undecoded); the whitespace before
/// the name and the "=" with any surrounding whitespace are spans of the
/// element's source, [lead0, lead1) and [eq0, eq1), or " " and "=" for an
/// attribute built in code (lead0 < 0).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Attr {
    pub(crate) name: String,
    pub(crate) raw: String,
    pub(crate) lead0: i32,
    pub(crate) lead1: i32,
    pub(crate) eq0: i32,
    pub(crate) eq1: i32,
    pub(crate) quote: u8,
}

/// builtAttr is an attribute set in code: one space before it, a bare "=".
pub(crate) fn built_attr(name: &str, quote: u8, raw: &str) -> Attr {
    todo!()
}

impl Attr {
    /// write writes a as it stands in a start tag of an element whose source
    /// is src.
    pub(crate) fn write(&self, buf: &mut Vec<u8>, src: &str) {
        todo!()
    }
}

impl Node {
    /// nameEnd returns the offset in the source just past the name in parsed
    /// element n's start tag, where its attributes begin.
    pub(crate) fn name_end(self) -> i64 {
        todo!()
    }

    /// scanAttr reads the attribute of parsed element n's start tag that
    /// follows offset pos (an attribute's end, or nameEnd). ok is false when
    /// none does. The tag was checked when it was parsed, so it is well
    /// formed.
    pub(crate) fn scan_attr(self, pos: i64) -> (Attr, i64, bool) {
        todo!()
    }

    /// eachAttr calls f with each attribute of element n in document order
    /// until f returns false.
    pub(crate) fn each_attr(self, f: &mut dyn FnMut(i64, &Attr) -> bool) {
        todo!()
    }

    /// firstAttr returns element n's first attribute.
    pub(crate) fn first_attr(self) -> Option<Attr> {
        todo!()
    }

    /// ownAttrList makes n's attributes its own, read from its start tag the
    /// first time, and returns them for changing. The caller records the
    /// change with attrsChanged.
    pub(crate) fn own_attr_list(self) -> Vec<Attr> {
        todo!()
    }

    /// attrsChanged records a change to n's attributes (made in
    /// ownAttrList's slice, stored back in x.attrs).
    pub(crate) fn attrs_changed(self) {
        todo!()
    }
}
