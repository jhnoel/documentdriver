use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrSyntax is returned when the bytes at a position are not a token
    /// this package can read: the source is not well formed there, or the
    /// position is not a token boundary.
    pub fn err_syntax = "xmlscan: not a token boundary"
}

/// Kind is the kind of a Token.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Text = 0,
    StartTag = 1,
    EmptyTag = 2,
    EndTag = 3,
    Comment = 4,
    CData = 5,
    PI = 6,
    Doctype = 7,
}

impl Kind {
    /// String returns the kind's name, for messages.
    pub fn string(self) -> String {
        todo!()
    }
}

/// Token is one lexed node of a source string: src[Start:End]. For a tag,
/// NameEnd is the end of its qualified name, which starts at Start+1
/// (Start+2 for an end tag); it is 0 for the other kinds.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token {
    pub kind: Kind,
    pub start: i64,
    pub end: i64,
    pub name_end: i64,
}

impl Token {
    /// IsElement reports whether t starts an element: a start or empty tag.
    pub fn is_element(self) -> bool {
        todo!()
    }

    /// Name returns the qualified name of tag t as written ("" unless t is a
    /// tag). It does not allocate.
    pub fn name<'a>(self, src: &'a str) -> &'a str {
        todo!()
    }

    /// Local returns the local part of tag t's name (the part after the
    /// prefix; "" unless t is a tag). It does not allocate.
    pub fn local<'a>(self, src: &'a str) -> &'a str {
        todo!()
    }
}

/// Next returns the token that starts at offset i of src. src should be
/// bytes tree.Check accepts (or a run of whole nodes of such bytes); a
/// position that does not start a token Next can read, or i outside src,
/// is ErrSyntax. Next does not allocate; the token is a span of src.
///
/// A walk over a part is
///
///     for i := 0; i < len(src); {
///         t, err := xmlscan.Next(src, i)
///         if err != nil { ... }
///         ...
///         i = t.End
///     }
///
/// Text runs to the next '<'. A tag's name, attributes (whitespace before
/// each, a name, '=', a quoted value without '<') and close are checked;
/// a comment, CDATA section or processing instruction runs to its
/// terminator; a DOCTYPE skips quoted strings and an internal subset as
/// tree does. Any other "<!" is ErrSyntax, as tree refuses it.
pub fn next(src: &str, i: i64) -> std::result::Result<Token, gostd::Error> {
    todo!()
}

/// until reads a token of kind k that starts at i, whose body begins skip
/// bytes in and ends with end.
pub(crate) fn until(src: &str, i: i64, skip: i64, end: &str, k: Kind) -> std::result::Result<Token, gostd::Error> {
    todo!()
}

/// doctype reads a DOCTYPE declaration at i, skipping quoted strings and
/// an internal subset (with its comments), as tree's scanDoctype does.
pub(crate) fn doctype(src: &str, i: i64) -> std::result::Result<Token, gostd::Error> {
    todo!()
}

/// nameAt returns the end of the name that starts at k: the first byte
/// that is whitespace, '>' or '/', or -1 when the name is empty, runs off
/// the end, or holds a byte no tag name can ('<', '=', a quote).
pub(crate) fn name_at(src: &str, k: i64) -> i64 {
    todo!()
}

/// endTag reads "</name S?>" at i.
pub(crate) fn end_tag(src: &str, i: i64) -> std::result::Result<Token, gostd::Error> {
    todo!()
}

/// startTag reads a start or empty-element tag at i, checking each
/// attribute.
pub(crate) fn start_tag(src: &str, i: i64) -> std::result::Result<Token, gostd::Error> {
    todo!()
}

/// ElementEnd returns, for the start tag t of src, the offset where its
/// matching end tag starts (the end of its content) and the offset just
/// past that end tag, counting nested elements; for an empty tag, t.End
/// twice. Any other token, an unclosed element or an end tag whose name
/// is not t's is ErrSyntax. It does not allocate.
pub fn element_end(src: &str, t: Token) -> std::result::Result<(i64, i64), gostd::Error> {
    todo!()
}
