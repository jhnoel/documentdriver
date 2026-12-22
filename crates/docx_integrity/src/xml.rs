use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

pub(crate) const XMLNS_NS: &str = "http://www.w3.org/2000/xmlns/";

/// qn is a resolved name: namespace, local part and the prefix written.
/// A view interns them, so its elements and attributes share a few dozen.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Qn {
    pub(crate) ns: String,
    pub(crate) local: String,
    pub(crate) prefix: String,
}

#[derive(Clone)]
pub(crate) struct Attribute {
    pub(crate) qn: Rc<Qn>,
    pub(crate) value: String,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct Decl {
    pub(crate) prefix: String,
    pub(crate) uri: String,
}

/// textRun is character data in an element (text and CDATA, references
/// decoded, line ends normalised), owner the element's index. A
/// document's runs are in document order, so a subtree's are the runs
/// between its element's t0 and t1.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextRun {
    pub(crate) s: String,
    pub(crate) owner: i32,
}

/// none is the index of no element.
pub(crate) const NONE: i64 = -1;

/// element is a namespace-resolved element of a document's view. The
/// view is columnar: elements stand in blocks in document order and refer
/// to each other, their attributes and their character data by index.
/// Comments and processing instructions are not kept: no check reads
/// them.
#[derive(Clone)]
pub(crate) struct Element {
    pub(crate) qn: RefCell<Option<Rc<Qn>>>,
    pub(crate) doc: Rc<Document>,
    /// index is the element's position in its document's elements in
    /// document order: the identity findings are located by. end is one
    /// past its last descendant's, so its subtree is [index, end).
    pub(crate) index: i32,
    pub(crate) end: Cell<i32>,
    /// parent, first (child) and next (sibling) are element indices, or
    /// none.
    pub(crate) parent: Cell<i32>,
    pub(crate) first: Cell<i32>,
    pub(crate) next: Cell<i32>,
    /// The attributes are doc.attrs[attr0 : attr0+nattr], the character
    /// data of the subtree doc.texts[t0:t1].
    pub(crate) attr0: Cell<i32>,
    pub(crate) nattr: Cell<i32>,
    pub(crate) t0: Cell<i32>,
    pub(crate) t1: Cell<i32>,
    /// decls reports namespace declarations on the element, in
    /// doc.decls.
    pub(crate) decls: Cell<bool>,
}

/// document is a parsed part: its root element and every element in
/// document order.
#[derive(Clone, Default)]
pub(crate) struct Document {
    pub(crate) root: RefCell<Option<Rc<Element>>>,
    pub(crate) blocks: RefCell<Vec<Vec<Element>>>,
    pub(crate) n: Cell<i32>,
    pub(crate) attrs: RefCell<Vec<Attribute>>,
    pub(crate) texts: RefCell<Vec<TextRun>>,
    /// "" is the default namespace
    pub(crate) decls: RefCell<std::collections::BTreeMap<i32, Vec<Decl>>>,
    /// starts are the byte offsets in the part of the elements, by index,
    /// when the part was parsed as it is (nil when parsing had to rewrite
    /// it: transcoded, or a fault corrected).
    pub(crate) starts: RefCell<Vec<i64>>,
}

/// blockShift sizes the blocks elements are allocated in.
pub(crate) const BLOCK_SHIFT: i64 = 10;

impl Document {
    /// el returns the element at index i, or nil for none.
    pub(crate) fn el(&self, i: i32) -> Option<Rc<Element>> {
        todo!()
    }

    /// at returns the element at index i, or nil when there is none.
    pub(crate) fn at(&self, i: i64) -> Option<Rc<Element>> {
        todo!()
    }

    /// size is the number of elements.
    pub(crate) fn size(&self) -> i64 {
        todo!()
    }

    /// elements yields every element in document order.
    pub(crate) fn elements(&self) -> impl Iterator<Item = Rc<Element>> {
        if true {
            todo!()
        }
        std::iter::empty()
    }
}

impl Element {
    /// up is the parent element, or nil for the root.
    pub(crate) fn up(&self) -> Option<Rc<Element>> {
        todo!()
    }

    /// firstEl is the first element child, or nil.
    pub(crate) fn first_el(&self) -> Option<Rc<Element>> {
        todo!()
    }

    /// nextEl is the next element sibling, or nil.
    pub(crate) fn next_el(&self) -> Option<Rc<Element>> {
        todo!()
    }

    /// attrs returns the element's attributes, namespace declarations
    /// excepted, in document order.
    pub(crate) fn attrs(&self) -> Vec<Attribute> {
        todo!()
    }

    /// is reports whether e is the element ns:local.
    pub(crate) fn is(&self, ns: &str, local: &str) -> bool {
        todo!()
    }

    /// attr returns e's attribute ns:local and whether it exists.
    pub(crate) fn attr(&self, ns: &str, local: &str) -> Option<String> {
        todo!()
    }

    /// attrOr returns the attribute's value, or "" when it is absent.
    pub(crate) fn attr_or(&self, ns: &str, local: &str) -> String {
        todo!()
    }

    /// firstChild returns e's first child element ns:local, or nil.
    pub(crate) fn first_child(&self, ns: &str, local: &str) -> Option<Rc<Element>> {
        todo!()
    }

    /// lookupPrefix returns the namespace prefix resolves to where e is in
    /// scope; an empty binding (xmlns="") counts as none.
    pub(crate) fn lookup_prefix(&self, prefix: &str) -> Option<String> {
        todo!()
    }

    /// text returns the concatenated character data of e's subtree.
    pub(crate) fn text(&self) -> String {
        todo!()
    }

    /// hasText reports whether e has character data that is not all white
    /// space directly in it.
    pub(crate) fn has_text(&self) -> bool {
        todo!()
    }
}

/// decodeXML decodes a part to UTF-8 text. OPC requires UTF-8 or UTF-16,
/// and the declaration must agree with the bytes. The error is the
/// category docxdriver reports. UTF-8 is returned as it is, not copied.
pub(crate) fn decode_xml(b: &str) -> (String, String) {
    todo!()
}

/// decodeUTF16 decodes UTF-16 code units, failing on unpaired surrogates.
pub(crate) fn decode_utf16(units: &[u16]) -> Option<String> {
    todo!()
}

/// declaredEncoding returns the encoding an XML declaration at the very
/// start of text names.
pub(crate) fn declared_encoding(text: &str) -> Option<String> {
    todo!()
}

/// charNotAllowed returns the disallowed-character message for rune r.
pub(crate) fn char_not_allowed(r: char) -> String {
    todo!()
}

/// parsePart parses a part's bytes, held as a string the view keeps (its
/// names, values and texts are substrings of it), into a resolved
/// document, or returns the error category docxdriver reports for it
/// (without the "xml: " prefix).
pub(crate) fn parse_part(b: &str) -> (Option<Rc<Document>>, String) {
    todo!()
}

/// parsePartTree is parsePart through the part's tree, without the scan.
pub(crate) fn parse_part_tree(b: &str) -> (Option<Rc<Document>>, String) {
    todo!()
}

/// partText decodes a part's bytes to the UTF-8 text the tokenizer reads,
/// or returns the error category of an encoding or character fault.
pub(crate) fn part_text(b: &str) -> (String, String) {
    todo!()
}

/// parseTree parses src, a part's text (b its bytes), through its tree,
/// rewriting the faults docxdriver's parser accepted.
pub(crate) fn parse_tree(b: &str, src: &str) -> (Option<Rc<Document>>, String) {
    todo!()
}

/// declareUTF8 rewrites the encoding an XML declaration at the start
/// names to UTF-8: decodeXML has checked it against the bytes and turned
/// UTF-16 into UTF-8, and the tokenizer reads UTF-8 only.
pub(crate) fn declare_utf8(src: &str) -> String {
    todo!()
}

/// build resolves a parsed part. It applies the one check docxdriver's
/// parser made that the tokenizer does not: no DTD.
pub(crate) fn build(d: ooxml_tree::Document) -> (Option<Rc<Document>>, String) {
    todo!()
}

impl Viewer {
    /// buildElement resolves n and its subtree, whose depth the tokenizer
    /// bounds at tree.MaxDepth.
    pub(crate) fn build_element(&mut self, n: impl Into<Option<Node>>) -> String {
        todo!()
    }
}

gostd::sentinel! {
    /// errView stops a scan whose part the view cannot resolve; the message
    /// is in viewer.msg.
    pub(crate) fn err_view = "integrity: view refused"
}

/// viewer builds a document's view from its nodes in document order, from
/// a tree (build) or as the part is read (tree.Scan). Names are interned.
#[derive(Clone)]
pub(crate) struct Viewer {
    pub(crate) doc: Rc<Document>,
    /// stack holds the open elements; last the last element child of
    /// each, or none.
    pub(crate) stack: Vec<i32>,
    pub(crate) last: Vec<i32>,
    pub(crate) names: std::collections::BTreeMap<Qn, Rc<Qn>>,
    pub(crate) msg: String,
}

impl ooxml_tree::Visitor for Viewer {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error> {
        todo!() // PORT: call the method of the same name
    }
}

/// newViewer returns an empty XML viewer.
pub(crate) fn new_viewer() -> Viewer {
    todo!()
}

impl Viewer {
    /// intern returns the canonical qualified name for ns, local and prefix.
    pub(crate) fn intern(&mut self, ns: &str, local: &str, prefix: &str) -> Rc<Qn> {
        todo!()
    }

    /// fail records msg and returns the viewer error.
    pub(crate) fn fail(&mut self, msg: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// newElement appends an element to the document.
    pub(crate) fn new_element(&self) -> Option<Rc<Element>> {
        todo!()
    }

    /// Start opens element n.
    pub fn start(&mut self, n: impl Into<Option<Node>>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// End closes the open element.
    pub fn end(&mut self, _arg0: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// Leaf adds character data to the open element; a DTD refuses the part.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}

/// startsIn returns the element offsets found in parsed, the bytes the
/// tokenizer read, as offsets in raw, the part's bytes: the same when the
/// two are equal, shifted past a byte order mark it lacks, and nil when
/// parsing rewrote the part.
pub(crate) fn starts_in(starts: &mut [i64], raw: &str, parsed: &str) -> Vec<i64> {
    todo!()
}

/// normalizeEOL converts CRLF and CR line ends in s to LF.
pub(crate) fn normalize_eol(s: &str) -> String {
    todo!()
}

/// decodeText decodes the references in well-formed character data and
/// normalises its line ends. Text with neither is returned as it is.
pub(crate) fn decode_text(raw: &str) -> String {
    todo!()
}

/// resolveRef resolves the body of a reference (between & and ;).
pub(crate) fn resolve_ref(body: &str) -> Option<String> {
    todo!()
}

/// charRef parses a character reference body ("#65", "#x41") as Rust's
/// quick-xml does: the value must be a Unicode scalar value other than 0.
pub(crate) fn char_ref(body: &str) -> Option<char> {
    todo!()
}

/// parseRustUint parses digits as Rust's from_str_radix does for an
/// unsigned type (an optional leading +), failing above limit.
pub(crate) fn parse_rust_uint(s: &str, base: u64, limit: u64) -> Option<u64> {
    todo!()
}

/// digitValue returns the value of c as a hexadecimal digit, or false.
pub(crate) fn digit_value(c: u8) -> Option<u64> {
    todo!()
}

/// isNCName reports whether s is an XML NCName (Namespaces in XML). docxdriver
/// tested Rust's alphabetic and alphanumeric classes instead, which refuse
/// valid names with combining marks and admit some invalid ones.
pub(crate) fn is_nc_name(s: &str) -> bool {
    todo!()
}
