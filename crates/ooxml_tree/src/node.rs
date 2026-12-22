use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Kind identifies the type of a Node.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    #[default]
    DocumentNode = 0,
    ElementNode = 1,
    TextNode = 2,
    CDataNode = 3,
    CommentNode = 4,
    PINode = 5,
    DoctypeNode = 6,
}

impl Kind {
    /// String returns the name of kind k, or "unknown" for an unrecognised kind.
    pub fn string(self) -> String {
        todo!()
    }
}

/// Node is one node of a lossless XML tree. A node remembers the source
/// buffer it was parsed from and its byte span there; until it or one of its
/// descendants changes, it is written back by copying that span.
///
/// A handle: copies are the same node, compared by identity.
#[derive(Copy, Clone)]
pub struct Node(pub(crate) &'static NodeData);

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Node {}

impl std::hash::Hash for Node {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.0, state)
    }
}

impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Node({:p})", self.0)
    }
}

/// What a [`Node`] points to.
#[derive(Default)]
pub struct NodeData {
    pub(crate) parent: Cell<Option<Node>>,
    /// first is the first child; next and prev link the siblings (links.go).
    pub(crate) first: Cell<Option<Node>>,
    pub(crate) next: Cell<Option<Node>>,
    pub(crate) prev: Cell<Option<Node>>,
    /// src is the source the node was parsed from, shared by every node of
    /// one parse (nil for nodes built in code); [start, end) is the node's
    /// full span in it.
    pub(crate) src: RefCell<Option<Rc<Source>>>,
    /// x holds what few nodes need, so that every node does not carry it.
    pub(crate) x: RefCell<Option<Rc<Extra>>>,
    pub(crate) start: Cell<i32>,
    pub(crate) end: Cell<i32>,
    /// Element fields, packed so that a node is 64 bytes on 64-bit
    /// platforms (TestBytesPerNode). The name is the nameLen bytes after the start tag's
    /// "<", or x.name (renamed, built, or longer than 65,534 bytes); the
    /// start tag ends tagLen bytes after start, or at x.tagEnd. The
    /// whitespace before the tag's > and the end tag's position are read
    /// from the source when needed (trailAt, endTagAt). An element's
    /// attributes are read from its start tag, unless it owns them
    /// (fOwnAttrs): then they are x.attrs.
    pub(crate) tag_len: Cell<u16>,
    pub(crate) name_len: Cell<u16>,
    pub(crate) kind: Cell<Kind>,
    pub(crate) flags: Cell<Flags>,
    /// local is where the local part of the name starts in it: past the
    /// ':', or 0 for none; localFar when the prefix is too long to count
    /// here, and x.local holds it.
    pub(crate) local: Cell<u16>,
}

/// flags are a node's boolean state.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Flags(pub u8);

/// original (or, for new elements, preferred) empty form
pub(crate) const F_SELF_CLOSE: Flags = Flags(1);

/// start tag must be rebuilt from its parts
pub(crate) const F_TAG_DIRTY: Flags = Flags(2);

/// this node or a descendant changed
pub(crate) const F_DIRTY: Flags = Flags(4);

/// the attributes are x.attrs, not the start tag's
pub(crate) const F_OWN_ATTRS: Flags = Flags(8);

/// the element declares namespaces: x.ns lists them
pub(crate) const F_DECLS: Flags = Flags(16);

/// the end tag as parsed no longer applies (renamed)
pub(crate) const F_END_LOST: Flags = Flags(32);

impl Node {
    /// has reports whether all of f are set on n.
    pub(crate) fn has(self, f: Flags) -> bool {
        todo!()
    }

    /// set sets or clears f on n.
    pub(crate) fn set(self, f: Flags, on: bool) {
        todo!()
    }
}

/// tagLen when the tag is longer: x.tagEnd holds its end
pub(crate) const TAG_LEN_FAR: i64 = 65535;

/// local when the prefix is longer: x.local holds it
pub(crate) const LOCAL_FAR: i64 = 65535;

/// extra is the rarely needed part of a node.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Extra {
    /// name is an element's qualified name when it is not in the source
    /// (nameLen is 0): renamed, built, or too long to count in nameLen.
    pub(crate) name: RefCell<String>,
    /// tagEnd is the end of the start tag when tagLen cannot hold it, and
    /// local where the name's local part starts when local cannot.
    pub(crate) tag_end: Cell<i32>,
    pub(crate) local: Cell<i32>,
    /// raw replaces the span for a non-element node that was created or
    /// rewritten, when hasRaw is set.
    pub(crate) raw: RefCell<String>,
    pub(crate) has_raw: Cell<bool>,
    /// nsHints maps prefixes used but not declared in a detached subtree
    /// to the namespace URIs they are meant to denote. They are resolved,
    /// and cleared, when the subtree is inserted.
    pub(crate) ns_hints: RefCell<std::collections::BTreeMap<String, String>>,
    /// attrs are the element's attributes once they are its own
    /// (ownAttrs).
    pub(crate) attrs: RefCell<Vec<Attr>>,
    /// ns are the element's namespace declarations in document order
    /// (decls), made when it is parsed and remade when its attributes
    /// change, so that a lookup does not read the start tag. Reading a
    /// tree changes nothing in it: reads are safe for concurrent use.
    pub(crate) ns: RefCell<Vec<NsDecl>>,
}

/// nsDecl is one namespace declaration: the prefix ("" for the default
/// namespace) and the URI, decoded.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NsDecl {
    pub(crate) prefix: String,
    pub(crate) uri: String,
}

/// source is the input of one parse, shared by its nodes. Names, values
/// and text without references are substrings of it, so reading them
/// copies nothing.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Source {
    pub(crate) s: String,
}

impl Node {
    /// ext returns n's extra part, creating it.
    pub(crate) fn ext(self) -> Option<Rc<Extra>> {
        todo!()
    }

    /// rawOverride returns the text replacing n's span, if any.
    pub(crate) fn raw_override(self) -> Option<String> {
        todo!()
    }

    /// hints returns n's namespace hints (nil when it has none).
    pub(crate) fn hints(self) -> std::collections::BTreeMap<String, String> {
        todo!()
    }

    /// source returns the text n was parsed from, or "".
    pub(crate) fn source(self) -> String {
        todo!()
    }

    /// span returns n's original text; n must have been parsed.
    pub(crate) fn span_(self) -> String {
        todo!()
    }

    /// startTagText returns n's original start tag; n must have been parsed.
    pub(crate) fn start_tag_text(self) -> String {
        todo!()
    }

    /// tagEnd returns the end of parsed element n's start tag in the source.
    pub(crate) fn tag_end(self) -> i32 {
        todo!()
    }

    /// setTagEnd records the end of parsed element n's start tag.
    pub(crate) fn set_tag_end(self, end: i32) {
        todo!()
    }

    /// tagClose returns where the start tag's > (or />) begins.
    pub(crate) fn tag_close(self) -> i32 {
        todo!()
    }

    /// trailAt returns the start of the whitespace between parsed element
    /// n's last attribute (or name) and its > or />.
    pub(crate) fn trail_at(self) -> i32 {
        todo!()
    }

    /// tagTrail returns the whitespace between the last attribute and > or />
    /// as parsed, "" for a built element.
    pub(crate) fn tag_trail(self) -> String {
        todo!()
    }

    /// endTagAt returns the start of parsed element n's end tag in the
    /// source, -1 if it is self-closing, renamed or built: the end tag is
    /// "</", the name as parsed, optional whitespace and ">", ending at end.
    pub(crate) fn end_tag_at(self) -> i32 {
        todo!()
    }

    /// endTag returns the end tag as written, "" if self-closing, renamed or
    /// built.
    pub(crate) fn end_tag_(self) -> String {
        todo!()
    }

    /// Kind reports the node's kind.
    pub fn kind(self) -> Kind {
        todo!()
    }

    /// Parent returns the node's parent, or nil for a document or detached node.
    pub fn parent(self) -> Option<Node> {
        todo!()
    }

    /// Children returns the node's children in document order, in a new
    /// slice. ChildrenSeq walks them without one.
    pub fn children(self) -> Vec<Node> {
        todo!()
    }

    /// Elements returns the element children of n, in a new slice.
    /// ElementsSeq walks them without one.
    pub fn elements(self) -> Vec<Node> {
        todo!()
    }

    /// Name returns an element's qualified name as written, such as "p:sp".
    /// For a processing instruction it returns the target.
    pub fn name(self) -> &'static str {
        todo!()
    }

    /// piName returns the target of processing instruction node n.
    pub(crate) fn pi_name(self) -> String {
        todo!()
    }

    /// qname returns element n's qualified name ("" for other kinds of node
    /// but processing instructions, whose target is Name's).
    pub(crate) fn qname(self) -> String {
        todo!()
    }

    /// Prefix returns the prefix of an element's name, or "" if unprefixed.
    pub fn prefix(self) -> &'static str {
        todo!()
    }

    /// Local returns the local part of an element's name.
    pub fn local(self) -> &'static str {
        todo!()
    }

    /// localAt returns where the local part of n's name starts in it.
    pub(crate) fn local_at(self) -> i32 {
        todo!()
    }

    /// setName sets element n's qualified name (x.name), and where its local
    /// part starts, so that Prefix and Local do not search it.
    pub(crate) fn set_name(self, name: &str) {
        todo!()
    }

    /// setLocal records where the local part of name, n's, starts.
    pub(crate) fn set_local(self, name: &str) {
        todo!()
    }

    /// Space returns the namespace URI of an element's name, resolved through
    /// the declarations in scope. It returns "" for an element in no namespace
    /// or with an undeclared prefix.
    pub fn space(self) -> &'static str {
        todo!()
    }

    /// Is reports whether n is an element with namespace URI uri and local name
    /// local.
    pub fn is(self, uri: &str, local: &str) -> bool {
        todo!()
    }

    /// Raw returns the bytes of a non-element node as they will be written
    /// (comment, PI, CDATA and doctype nodes include their delimiters; text is
    /// undecoded). For an element it returns its serialisation. The slice is
    /// the caller's.
    pub fn raw(self) -> Vec<u8> {
        todo!()
    }

    /// RawString is Raw as a string. For a node other than an element or
    /// the document it copies nothing.
    pub fn raw_string(self) -> &'static str {
        todo!()
    }

    /// Modified reports whether the node or any descendant changed since it was
    /// parsed. Newly built nodes count as modified.
    pub fn modified(self) -> bool {
        todo!()
    }

    /// Span returns the node's byte span in the buffer it was parsed from, and
    /// false if the node was built in code.
    pub fn span(self) -> Option<(i64, i64)> {
        todo!()
    }

    /// SpanIn returns the node's byte span in the bytes d was parsed from, and
    /// false if the node was not parsed with d (built in code, or parsed from
    /// a fragment or by another Parse, of the same bytes or not). Nodes keep
    /// their span when they are modified or moved, so it identifies an
    /// original node across edits.
    pub fn span_in(self, d: Document) -> Option<(i64, i64)> {
        todo!()
    }

    /// IsDecl reports whether n is the XML declaration.
    pub fn is_decl(self) -> bool {
        todo!()
    }
}

/// piTarget returns the processing instruction target in raw markup.
pub(crate) fn pi_target(raw: &str) -> String {
    todo!()
}

/// splitQName splits qualified name q into its prefix and local parts.
pub(crate) fn split_q_name(q: &str) -> (String, String) {
    todo!()
}

impl Node {
    /// markDirty records that n changed, and with it every ancestor.
    pub(crate) fn mark_dirty(self) {
        todo!()
    }
}

/// Document is a parsed XML part.
///
/// A handle: copies are the same document, compared by identity.
#[derive(Copy, Clone)]
pub struct Document(pub(crate) &'static DocumentData);

impl PartialEq for Document {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self.0, other.0)
    }
}

impl Eq for Document {}

impl std::hash::Hash for Document {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(self.0, state)
    }
}

impl std::fmt::Debug for Document {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Document({:p})", self.0)
    }
}

/// What a [`Document`] points to.
#[derive(Default)]
pub struct DocumentData {
    pub(crate) node: Cell<Option<Node>>,
}

impl Document {
    /// Node returns the document node, whose children are the prolog, the root
    /// element and any trailing comments or PIs.
    pub fn node(self) -> Node {
        todo!()
    }

    /// Root returns the document element.
    pub fn root(self) -> Option<Node> {
        todo!()
    }

    /// Modified reports whether anything in the document changed.
    pub fn modified(self) -> bool {
        todo!()
    }

    /// Original returns the bytes the document was parsed from, a copy that
    /// is the caller's.
    pub fn original(self) -> &'static [u8] {
        todo!()
    }

    /// OriginalString returns the text the document was parsed from, without
    /// a copy.
    pub fn original_string(self) -> &'static str {
        todo!()
    }
}
