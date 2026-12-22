use crate::*;
use gostd::strings::{bytes, same};
use ooxml_xmlscan::is_space;
use std::cell::{Cell, RefCell};
use std::rc::Rc;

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
        match self {
            Kind::DocumentNode => "document",
            Kind::ElementNode => "element",
            Kind::TextNode => "text",
            Kind::CDataNode => "cdata",
            Kind::CommentNode => "comment",
            Kind::PINode => "pi",
            Kind::DoctypeNode => "doctype",
        }
        .to_string()
    }
}

/// Node is one node of a lossless XML tree. A node remembers the source
/// buffer it was parsed from and its byte span there; until it or one of its
/// descendants changes, it is written back by copying that span.
///
/// A handle: copies are the same node, compared by identity.
#[derive(Copy, Clone)]
pub struct Node(pub(crate) Data);

/// Data is how a [`Node`] reaches what it points to. Every use of a node
/// (each accessor and setter, a comparison, a hash, Debug) comes through its
/// Deref, which with the feature recycle-check refuses a node that was taken
/// back.
#[derive(Copy, Clone)]
pub(crate) struct Data(&'static NodeData);

impl std::ops::Deref for Data {
    type Target = NodeData;

    #[inline(always)]
    #[cfg_attr(feature = "recycle-check", track_caller)]
    fn deref(&self) -> &NodeData {
        #[cfg(feature = "recycle-check")]
        assert!(!self.0.dead.get(), "use of a recycled node");
        self.0
    }
}

impl Node {
    /// of returns the handle of d.
    pub(crate) fn of(d: &'static NodeData) -> Node {
        Node(Data(d))
    }
}

impl PartialEq for Node {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(&*self.0, &*other.0)
    }
}

impl Eq for Node {}

impl std::hash::Hash for Node {
    fn hash<H: std::hash::Hasher>(&self, state: &mut H) {
        std::ptr::hash(&*self.0, state)
    }
}

impl std::fmt::Debug for Node {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Node({:p})", &*self.0)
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
    pub(crate) src: Cell<Option<&'static Source>>,
    /// x holds what few nodes need, so that every node does not carry it.
    pub(crate) x: Cell<Option<&'static Extra>>,
    pub(crate) start: Cell<i32>,
    pub(crate) end: Cell<i32>,
    /// Element fields, packed so that a node is 64 bytes on 64-bit
    /// platforms. The name is the nameLen bytes after the start tag's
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
    /// dead is set once the node was taken back.
    #[cfg(feature = "recycle-check")]
    pub(crate) dead: Cell<bool>,
}

/// flags are a node's boolean state.
#[derive(Copy, Clone, Default)]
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
        self.0.flags.get().0 & f.0 == f.0
    }

    /// set sets or clears f on n.
    pub(crate) fn set(self, f: Flags, on: bool) {
        let old = self.0.flags.get().0;
        self.0
            .flags
            .set(Flags(if on { old | f.0 } else { old & !f.0 }));
    }
}

/// tagLen when the tag is longer: x.tagEnd holds its end
pub(crate) const TAG_LEN_FAR: u16 = 65535;

/// local when the prefix is longer: x.local holds it
pub(crate) const LOCAL_FAR: u16 = 65535;

/// extra is the rarely needed part of a node.
#[derive(Clone, Default)]
pub(crate) struct Extra {
    /// name is an element's qualified name when it is not in the source
    /// (nameLen is 0): renamed, built, or too long to count in nameLen.
    pub(crate) name: Cell<&'static str>,
    /// tagEnd is the end of the start tag when tagLen cannot hold it, and
    /// local where the name's local part starts when local cannot.
    pub(crate) tag_end: Cell<i32>,
    pub(crate) local: Cell<i32>,
    /// raw replaces the span for a non-element node that was created or
    /// rewritten, when set.
    pub(crate) raw: Cell<Option<&'static str>>,
    /// nsHints maps prefixes used but not declared in a detached subtree
    /// to the namespace URIs they are meant to denote. They are resolved,
    /// and cleared, when the subtree is inserted.
    pub(crate) ns_hints: RefCell<Option<Rc<[NsDecl]>>>,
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
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct NsDecl {
    pub(crate) prefix: &'static str,
    pub(crate) uri: &'static str,
}

/// source is the input of one parse, shared by its nodes. Names, values
/// and text without references are substrings of it, so reading them
/// copies nothing. Its address identifies the parse; only the source of
/// scan's transient nodes is used again.
pub(crate) struct Source {
    pub(crate) s: Cell<&'static str>,
}

impl Node {
    /// ext returns n's extra part, creating it.
    pub(crate) fn ext(self) -> &'static Extra {
        self.0.x.get().unwrap_or_else(|| {
            let x = Box::leak(Box::<Extra>::default());
            self.0.x.set(Some(x));
            x
        })
    }

    /// rawOverride returns the text replacing n's span, if any.
    pub(crate) fn raw_override(self) -> Option<&'static str> {
        self.0.x.get()?.raw.get()
    }

    /// hint returns the namespace n's hints give prefix, if any.
    pub(crate) fn hint(self, prefix: &str) -> Option<&'static str> {
        let hints = self.0.x.get()?.ns_hints.borrow();
        hints
            .as_ref()?
            .iter()
            .find(|h| h.prefix == prefix)
            .map(|h| h.uri)
    }

    /// source returns the text n was parsed from, or "".
    pub(crate) fn source(self) -> &'static str {
        self.0.src.get().map_or("", |src| src.s.get())
    }

    /// span returns n's original text; n must have been parsed.
    pub(crate) fn span_(self) -> &'static str {
        &self.source()[self.0.start.get() as usize..self.0.end.get() as usize]
    }

    /// startTagText returns n's original start tag; n must have been parsed.
    pub(crate) fn start_tag_text(self) -> &'static str {
        &self.source()[self.0.start.get() as usize..self.tag_end() as usize]
    }

    /// raw_str returns the text of n, not an element or the document, as it
    /// is written.
    pub(crate) fn raw_str(self) -> &'static str {
        self.raw_override().unwrap_or_else(|| self.span_())
    }

    /// tagEnd returns the end of parsed element n's start tag in the source.
    pub(crate) fn tag_end(self) -> i32 {
        let len = self.0.tag_len.get();
        if len == TAG_LEN_FAR {
            return self.ext().tag_end.get();
        }
        self.0.start.get() + i32::from(len)
    }

    /// setTagEnd records the end of parsed element n's start tag.
    pub(crate) fn set_tag_end(self, end: i32) {
        let len = u16::try_from(end - self.0.start.get()).unwrap_or(TAG_LEN_FAR);
        self.0.tag_len.set(len);
        if len == TAG_LEN_FAR {
            self.ext().tag_end.set(end);
        }
    }

    /// tagClose returns where the start tag's > (or />) begins.
    pub(crate) fn tag_close(self) -> i32 {
        self.tag_end() - if self.has(F_SELF_CLOSE) { 2 } else { 1 }
    }

    /// trailAt returns the start of the whitespace between parsed element
    /// n's last attribute (or name) and its > or />.
    pub(crate) fn trail_at(self) -> i32 {
        let src = self.source().as_bytes();
        let mut end = self.tag_close();
        while end > self.0.start.get() && is_space(src[end as usize - 1]) {
            end -= 1;
        }
        end
    }

    /// tagTrail returns the whitespace between the last attribute and > or />
    /// as parsed, "" for a built element.
    pub(crate) fn tag_trail(self) -> &'static str {
        if self.0.src.get().is_none() {
            return "";
        }
        &self.source()[self.trail_at() as usize..self.tag_close() as usize]
    }

    /// endTagAt returns the start of parsed element n's end tag in the
    /// source, None if it is self-closing, renamed or built: the end tag is
    /// "</", the name as parsed, optional whitespace and ">", ending at end.
    pub(crate) fn end_tag_at(self) -> Option<usize> {
        if self.0.src.get().is_none()
            || self.0.kind.get() != Kind::ElementNode
            || self.has(F_SELF_CLOSE)
            || self.has(F_END_LOST)
        {
            return None;
        }
        let src = self.source().as_bytes();
        let mut e = self.0.end.get() as usize - 1;
        while is_space(src[e - 1]) {
            e -= 1;
        }
        Some(e - self.qname().len() - 2)
    }

    /// endTag returns the end tag as written, "" if self-closing, renamed or
    /// built.
    pub(crate) fn end_tag_(self) -> &'static str {
        match self.end_tag_at() {
            Some(at) => &self.source()[at..self.0.end.get() as usize],
            None => "",
        }
    }

    /// Kind reports the node's kind.
    pub fn kind(self) -> Kind {
        self.0.kind.get()
    }

    /// Parent returns the node's parent, or nil for a document or detached node.
    pub fn parent(self) -> Option<Node> {
        self.0.parent.get()
    }

    /// Children returns the node's children in document order, in a new
    /// slice. ChildrenSeq walks them without one.
    pub fn children(self) -> Vec<Node> {
        self.children_seq().collect()
    }

    /// Elements returns the element children of n, in a new slice.
    /// ElementsSeq walks them without one.
    pub fn elements(self) -> Vec<Node> {
        self.elements_seq().collect()
    }

    /// Name returns an element's qualified name as written, such as "p:sp".
    /// For a processing instruction it returns the target.
    pub fn name(self) -> &'static str {
        if self.0.kind.get() == Kind::PINode {
            return self.pi_name();
        }
        self.qname()
    }

    /// piName returns the target of processing instruction node n.
    pub(crate) fn pi_name(self) -> &'static str {
        pi_target(self.raw_str())
    }

    /// qname returns element n's qualified name ("" for other kinds of node
    /// but processing instructions, whose target is Name's).
    pub(crate) fn qname(self) -> &'static str {
        let len = self.0.name_len.get();
        if len > 0 {
            let start = self.0.start.get() as usize + 1;
            return &self.source()[start..start + usize::from(len)];
        }
        self.0.x.get().map_or("", |x| x.name.get())
    }

    /// Prefix returns the prefix of an element's name, or "" if unprefixed.
    pub fn prefix(self) -> &'static str {
        match self.local_at() {
            0 => "",
            l => &self.qname()[..l - 1],
        }
    }

    /// local_is reports whether the local part of an element's name is local:
    /// Local compared, without cutting it out. Most names a walk asks about
    /// differ in length already, which is settled where it is asked.
    #[inline(always)]
    pub fn local_is(self, local: &str) -> bool {
        let (len, at) = (self.0.name_len.get(), self.0.local.get());
        if len == 0 || at == LOCAL_FAR {
            return self.local() == local;
        }
        usize::from(len.wrapping_sub(at)) == local.len() && self.local_reads(len, at, local)
    }

    /// local_reads is local_is for a name of len bytes in the source whose
    /// local part starts at at and is as long as local.
    fn local_reads(self, len: u16, at: u16, local: &str) -> bool {
        let start = self.0.start.get() as usize + 1;
        self.source()
            .as_bytes()
            .get(start + usize::from(at)..start + usize::from(len))
            .is_some_and(|name| bytes::same(name, local.as_bytes()))
    }

    /// Local returns the local part of an element's name.
    pub fn local(self) -> &'static str {
        let (len, at) = (usize::from(self.0.name_len.get()), self.0.local.get());
        if len == 0 || at == LOCAL_FAR {
            return &self.qname()[self.local_at()..];
        }
        let start = self.0.start.get() as usize + 1;
        &self.source()[start + usize::from(at)..start + len]
    }

    /// localAt returns where the local part of n's name starts in it.
    pub(crate) fn local_at(self) -> usize {
        match self.0.local.get() {
            LOCAL_FAR => self.ext().local.get() as usize,
            l => usize::from(l),
        }
    }

    /// setName sets element n's qualified name (x.name), and where its local
    /// part starts, so that Prefix and Local do not search it.
    pub(crate) fn set_name(self, name: &'static str) {
        self.ext().name.set(name);
        self.0.name_len.set(0);
        self.set_local(name);
    }

    /// setLocal records where the local part of name, n's, starts.
    pub(crate) fn set_local(self, name: &str) {
        let l = name.bytes().position(|c| c == b':').map_or(0, |i| i + 1);
        let near = u16::try_from(l).unwrap_or(LOCAL_FAR);
        self.0.local.set(near);
        if near == LOCAL_FAR {
            self.ext().local.set(off(l));
        }
    }

    /// Space returns the namespace URI of an element's name, resolved through
    /// the declarations in scope. It returns "" for an element in no namespace
    /// or with an undeclared prefix.
    pub fn space(self) -> &'static str {
        self.lookup_prefix(self.prefix()).unwrap_or_default()
    }

    /// Is reports whether n is an element with namespace URI uri and local name
    /// local.
    pub fn is(self, uri: &str, local: &str) -> bool {
        self.0.kind.get() == Kind::ElementNode && self.local_is(local) && same(self.space(), uri)
    }

    /// Raw returns the bytes of a non-element node as they will be written
    /// (comment, PI, CDATA and doctype nodes include their delimiters; text is
    /// undecoded). For an element it returns its serialisation. The slice is
    /// the caller's.
    pub fn raw(self) -> Vec<u8> {
        match self.0.kind.get() {
            Kind::ElementNode | Kind::DocumentNode => self.bytes(),
            _ => self.raw_str().as_bytes().to_vec(),
        }
    }

    /// RawString is Raw as a string. For a node other than an element or
    /// the document it copies nothing; for those, use raw: the copy made here
    /// is never freed.
    pub fn raw_string(self) -> &'static str {
        if matches!(self.0.kind.get(), Kind::ElementNode | Kind::DocumentNode) {
            let mut buf = String::new();
            self.write_to(&mut buf);
            return keep(buf);
        }
        self.raw_str()
    }

    /// Modified reports whether the node or any descendant changed since it was
    /// parsed. Newly built nodes count as modified.
    pub fn modified(self) -> bool {
        self.has(F_DIRTY)
    }

    /// Span returns the node's byte span in the buffer it was parsed from, and
    /// false if the node was built in code.
    pub fn span(self) -> Option<(i64, i64)> {
        self.0.src.get()?;
        Some((i64::from(self.0.start.get()), i64::from(self.0.end.get())))
    }

    /// SpanIn returns the node's byte span in the bytes d was parsed from, and
    /// false if the node was not parsed with d (built in code, or parsed from
    /// a fragment or by another Parse, of the same bytes or not). Nodes keep
    /// their span when they are modified or moved, so it identifies an
    /// original node across edits.
    pub fn span_in(self, d: Document) -> Option<(i64, i64)> {
        let (own, doc) = (self.0.src.get()?, d.0.0.src.get()?);
        if !std::ptr::eq(own, doc) {
            return None;
        }
        self.span()
    }

    /// IsDecl reports whether n is the XML declaration.
    pub fn is_decl(self) -> bool {
        self.0.kind.get() == Kind::PINode && self.name().eq_ignore_ascii_case("xml")
    }
}

/// piTarget returns the processing instruction target in raw markup.
pub(crate) fn pi_target(raw: &str) -> &str {
    let rest = &raw[2..];
    &rest[..rest
        .bytes()
        .position(|c| is_space(c) || c == b'?')
        .unwrap_or(rest.len())]
}

/// splitQName splits qualified name q into its prefix and local parts.
pub(crate) fn split_q_name(q: &str) -> (&str, &str) {
    match q.bytes().position(|c| c == b':') {
        Some(i) => (&q[..i], &q[i + 1..]),
        None => ("", q),
    }
}

impl Node {
    /// markDirty records that n changed, and with it every ancestor.
    pub(crate) fn mark_dirty(self) {
        let mut p = Some(self);
        while let Some(n) = p.filter(|n| !n.has(F_DIRTY)) {
            n.set(F_DIRTY, true);
            p = n.0.parent.get();
        }
    }
}

/// Document is a parsed XML part.
///
/// A handle: copies are the same document, compared by identity.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct Document(pub(crate) Node);

impl Document {
    /// Node returns the document node, whose children are the prolog, the root
    /// element and any trailing comments or PIs.
    pub fn node(self) -> Node {
        self.0
    }

    /// Root returns the document element.
    pub fn root(self) -> Option<Node> {
        self.0.first_element()
    }

    /// Modified reports whether anything in the document changed.
    pub fn modified(self) -> bool {
        self.0.has(F_DIRTY)
    }

    /// Original returns the bytes the document was parsed from, a copy that
    /// is the caller's.
    pub fn original(self) -> &'static [u8] {
        self.0.source().as_bytes()
    }

    /// OriginalString returns the text the document was parsed from, without
    /// a copy.
    pub fn original_string(self) -> &'static str {
        self.0.source()
    }
}
