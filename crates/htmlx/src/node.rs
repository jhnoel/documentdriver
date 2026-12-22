use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Attr is an attribute.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attr {
    pub name: String,
    pub value: String,
}

/// Node is an element (Tag set) or a text node (Tag empty).
///
/// Offsets are bytes of the input as the parser reads it, with CR and
/// CRLF read as LF (NormalizeNewlines; the input itself when it has no
/// CR).
#[derive(Clone, Default)]
pub struct Node {
    pub tag: RefCell<String>,
    pub attrs: RefCell<Vec<Attr>>,
    pub kids: RefCell<Vec<Rc<Node>>>,
    pub text: RefCell<String>,
    /// Off is the parser's position when the node was added: for an
    /// element its start tag made, the offset just after that tag; for
    /// one the parser implied (a tbody, or a p an unmatched </p> makes),
    /// the offset just after the token that implied it; for a text node,
    /// the offset just after the token that ended the text. It places
    /// errors; it is not where the node starts.
    pub off: i64,
    /// Start is the offset of the '<' of the start tag that made the
    /// element, -1 for an element the parser implied. End is the offset
    /// just after the end tag that closed it (for a void or self-closing
    /// element, just after its start tag, Off), and -1 when no end tag of
    /// its own closed it: another tag or the end of the input did. So
    /// input[Start:End] is the element as written when both are set. A
    /// text node has neither (0).
    pub start: Cell<i64>,
    pub end: Cell<i64>,
}

impl Node {
    /// Attr returns the value of the first attribute named name.
    pub fn attr(&self, name: &str) -> Option<String> {
        todo!()
    }

    /// TextContent concatenates the text of n and its descendants. Trees from
    /// this package are at most MaxDepth deep, which bounds the recursion.
    pub fn text_content(&self) -> String {
        todo!()
    }

    /// textContent appends the text of n and its descendants to b.
    pub(crate) fn text_content_(&self, b: &mut String) {
        todo!()
    }
}

/// MaxDepth is the deepest element nesting the parser accepts.
pub const MAX_DEPTH: i64 = 128;
