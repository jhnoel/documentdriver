use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Attr is one attribute of a tag as written, as offsets into the source.
/// src[Start:NameStart] is the whitespace before it (so src[Start:End()]
/// is the whole attribute, to drop it), src[NameStart:NameEnd] its
/// qualified name, src[ValueStart:ValueEnd] its raw value between the
/// quotes, and src[ValueStart-1] the quote.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attr {
    pub start: i64,
    pub name_start: i64,
    pub name_end: i64,
    pub value_start: i64,
    pub value_end: i64,
}

impl Attr {
    /// Name returns the attribute's qualified name as written. It does not
    /// allocate.
    pub fn name<'a>(self, src: &'a str) -> &'a str {
        todo!()
    }

    /// Raw returns the attribute's value as written between its quotes,
    /// references undecoded. It does not allocate.
    pub fn raw<'a>(self, src: &'a str) -> &'a str {
        todo!()
    }

    /// Value returns the attribute's decoded value (DecodeAttr of Raw). It
    /// returns Raw itself when there is nothing to decode.
    pub fn value<'a>(self, src: &'a str) -> std::borrow::Cow<'a, str> {
        todo!()
    }

    /// Quote returns the attribute's quote character: a double or a single quote.
    pub fn quote(self, src: &str) -> u8 {
        todo!()
    }

    /// End returns the offset just past the attribute's closing quote.
    pub fn end(self) -> i64 {
        todo!()
    }
}

/// attrAt reads the attribute whose name starts at k, with its leading
/// whitespace starting at start: name, S? '=' S?, a quoted value holding
/// no '<'.
pub(crate) fn attr_at(src: &str, start: i64, k: i64) -> Option<Attr> {
    todo!()
}

/// nextAttr returns the attribute after offset k of tag t (k is NameEnd
/// or an attribute's End), or false at the tag's close.
pub(crate) fn next_attr(src: &str, t: Token, k: i64) -> Option<Attr> {
    todo!()
}

/// Attrs yields the attributes of tag t of src in document order,
/// namespace declarations included. t must come from Next (a start or
/// empty tag; any other token yields nothing). It does not allocate.
pub fn attrs<'a>(src: &'a str, t: Token) -> impl Iterator<Item = Attr> + 'a {
    if true {
        todo!()
    }
    std::iter::empty()
}

/// FindAttr returns the attribute of tag t of src whose qualified name as
/// written is qname (the first, if a malformed tag repeats it). It does
/// not allocate.
pub fn find_attr(src: &str, t: Token, qname: &str) -> Option<Attr> {
    todo!()
}
