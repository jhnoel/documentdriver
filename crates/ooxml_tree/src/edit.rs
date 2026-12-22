use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrNotElement is returned when an element operation is applied to another
    /// kind of node.
    pub fn err_not_element = "tree: not an element"
}

/// Attribute is an attribute's qualified name and decoded value.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Attribute {
    pub name: String,
    pub value: String,
}

impl Node {
    /// Attrs returns the attributes of an element in document order, namespace
    /// declarations included, with decoded values.
    pub fn attrs(self) -> Vec<Attribute> {
        todo!()
    }

    /// findAttr returns the attribute with qualified name qname and its index.
    pub(crate) fn find_attr(self, qname: &str) -> (Attr, i64) {
        todo!()
    }

    /// findAttrNS returns the attribute with namespace URI uri and local name
    /// local, and its index.
    pub(crate) fn find_attr_ns(self, uri: &str, local: &str) -> (Attr, i64) {
        todo!()
    }

    /// Attr returns the decoded value of the attribute with qualified name qname
    /// as written (for example "r:id").
    pub fn attr(self, qname: &str) -> Option<std::borrow::Cow<'static, str>> {
        todo!()
    }

    /// AttrNS returns the decoded value of the attribute with namespace URI uri
    /// ("" for an unprefixed attribute) and local name local.
    pub fn attr_ns(self, uri: &str, local: &str) -> Option<std::borrow::Cow<'static, str>> {
        todo!()
    }

    /// AttrRaw returns an attribute's value exactly as written between its
    /// quotes, references undecoded. The slice is the caller's.
    pub fn attr_raw(self, qname: &str) -> Option<&'static str> {
        todo!()
    }

    /// SetAttr sets the attribute qname to value. An existing attribute keeps
    /// its position, leading whitespace and quote character; only its value is
    /// re-escaped. A new attribute is appended after the last one, preceded by a
    /// single space and quoted like the element's existing attributes. Setting a
    /// value equal to the current decoded value changes nothing. A prefixed name
    /// must use a prefix declared in scope.
    pub fn set_attr(self, qname: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// SetAttrNS sets the attribute with namespace URI uri and local name local.
    /// It reuses the existing attribute if there is one, else a prefix already
    /// bound to uri in scope; failing both it declares prefix on n itself.
    pub fn set_attr_ns(self, uri: &str, prefix: &str, local: &str, value: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveAttr removes the attribute qname together with its leading
    /// whitespace. It reports whether the attribute existed.
    pub fn remove_attr(self, qname: &str) -> bool {
        todo!()
    }
}

/// hasAttr reports whether node n has an attribute with qualified name qname.
pub(crate) fn has_attr(n: Node, qname: &str) -> bool {
    todo!()
}

/// preferredQuote returns the quote character of n's first attribute, or the
/// nearest ancestor's, defaulting to '"'.
pub(crate) fn preferred_quote(n: Node) -> u8 {
    todo!()
}

/// NewElement builds a detached, empty element. prefix is the prefix to use
/// if no prefix for uri is in scope where it is inserted; when one is, the
/// element takes that prefix instead. Pass uri "" for an element in no
/// namespace.
pub fn new_element(uri: &str, prefix: &str, local: &str) -> std::result::Result<Node, gostd::Error> {
    todo!()
}

/// NewText builds a detached text node holding s, escaped. An empty s
/// gives an empty text node (its raw bytes are empty, not missing).
pub fn new_text(s: &str) -> Node {
    todo!()
}

/// NewRaw builds a detached comment, PI, CDATA or text node from its raw
/// bytes (delimiters included), checking that they tokenise as one node of
/// that kind.
pub fn new_raw(kind: Kind, raw: &[u8]) -> std::result::Result<Node, gostd::Error> {
    todo!()
}

impl Node {
    /// Text returns the decoded character data of n's text and CDATA children.
    /// When one child holds it all and has no references or CRs, it is a
    /// substring of the source: nothing is copied.
    pub fn text(self) -> std::borrow::Cow<'static, str> {
        todo!()
    }

    /// Data returns the decoded character data of a text or CDATA node, and ""
    /// for any other kind of node. Text without references or CRs is not
    /// copied.
    pub fn data(self) -> std::borrow::Cow<'static, str> {
        todo!()
    }

    /// SetText replaces all children of element n with a single text node
    /// holding s. If n already holds exactly that text, nothing changes.
    pub fn set_text(self, s: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// isChild reports whether c is a child of n.
    pub(crate) fn is_child(self, c: impl Into<Option<Node>>) -> bool {
        todo!()
    }

    /// canHold returns an error unless detached node c may be inserted as a child of n.
    pub(crate) fn can_hold(self, c: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// insertBefore inserts the detached node c before ref, a child of n (at
    /// the end when ref is nil), resolving c's namespace hints.
    pub(crate) fn insert_before_(self, c: Node, ref_: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// refAt returns the child before which an insert at index i goes (nil at
    /// the end), and false when i is out of range. It is O(i).
    pub(crate) fn ref_at(self, i: i64) -> Option<Option<Node>> {
        todo!()
    }

    /// InsertAt inserts the detached node c as the i-th child of n (counting all
    /// child nodes, text included). Namespace hints on c are resolved against
    /// the declarations in scope at n. It walks to the i-th child: O(i).
    pub fn insert_at(self, i: i64, c: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// AppendChild inserts c as the last child of n.
    pub fn append_child(self, c: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// InsertBefore inserts c immediately before ref, a child of n. A nil ref
    /// appends.
    pub fn insert_before(self, c: Node, ref_: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// InsertAfter inserts c immediately after ref, a child of n.
    pub fn insert_after(self, c: Node, ref_: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// RemoveChild detaches c from n. Surrounding whitespace text is left as it
    /// is.
    pub fn remove_child(self, c: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Remove detaches n from its parent.
    pub fn remove(self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// ReplaceChild puts the detached node c where old is and detaches old.
    pub fn replace_child(self, c: Node, old: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// InsertFragment parses frag (see ParseFragment) and inserts its nodes as
    /// children of n starting at index i. It returns the inserted nodes. Either
    /// all nodes are inserted or none.
    pub fn insert_fragment(self, i: i64, frag: &[u8], ns: &std::collections::BTreeMap<String, String>) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }

    /// insertNodes inserts nodes, detached and fresh from a parse, before ref
    /// (at the end when nil): all of them or, when one would not adopt, none.
    pub(crate) fn insert_nodes(self, nodes: &[Node], ref_: impl Into<Option<Node>>) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }

    /// ReplaceWithFragment replaces child old of n with the nodes parsed from
    /// frag and returns them.
    pub fn replace_with_fragment(self, old: impl Into<Option<Node>>, frag: &[u8], ns: &std::collections::BTreeMap<String, String>) -> std::result::Result<Vec<Node>, gostd::Error> {
        todo!()
    }
}

/// adoptCheck reports whether adopt would fail, without changing c.
pub(crate) fn adopt_check(parent: Node, c: Node) -> std::result::Result<(), gostd::Error> {
    todo!()
}

impl Node {
    /// Rename changes element n's local name, keeping its prefix (and so its
    /// namespace), its attributes and its children: w:t becomes w:delText.
    /// Renaming to the current name changes nothing.
    pub fn rename(self, local: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
