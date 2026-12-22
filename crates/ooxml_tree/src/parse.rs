use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SyntaxError reports XML that is not well formed.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SyntaxError {
    /// byte offset into the input
    pub offset: i64,
    /// 1-based line number
    pub line: i64,
    pub msg: String,
}

impl gostd::ErrorValue for SyntaxError {
    fn message(&self) -> String {
        todo!()
    }
}

pub(crate) const BOM: &str = "\u{feff}";

/// MaxDepth is the deepest element nesting Parse and ParseFragment accept;
/// the document element is at depth 1. Deeper input is a SyntaxError. The
/// deepest part in the corpus (corpus/repos and corpus/web, about 53,000
/// XML parts, measured 2026-11-13) nests 25 elements, so 512 leaves a wide
/// margin, also for Word's nested tables. It bounds every recursive walk
/// over a parsed tree.
pub const MAX_DEPTH: i64 = 512;

/// Parse tokenises src into a lossless tree. It keeps a copy of src
/// (ParseString keeps the string it is given). Parse enforces well-formedness,
/// including namespace well-formedness; it does not read a DTD or expand
/// entities other than the predefined ones.
pub fn parse(src: &[u8]) -> std::result::Result<Document, gostd::Error> {
    todo!()
}

/// ParseString is Parse of the text src, which the tree keeps without a
/// copy: names, attribute values and text the tree returns are substrings
/// of it where they need no decoding.
pub fn parse_string(src: &'static str) -> std::result::Result<Document, gostd::Error> {
    todo!()
}

/// Check reports whether b is a well-formed XML document, tokenising it as
/// Parse does but without keeping a tree: it holds only the open elements,
/// so checking a part costs memory in its depth, not its size. When b has
/// several faults, the one reported may differ from Parse's (namespace
/// faults are found as their element is read rather than after the whole
/// document).
pub fn check(b: &[u8]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// Visitor receives the nodes Scan reads, in document order. A node it is
/// given is not attached to a tree (Parent and Children are nil) and is
/// valid as long as the source is; an error stops the scan and is
/// returned.
pub trait Visitor {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error>;
    /// Leaf is called for every other node: text, CDATA, comment,
    /// processing instruction and doctype, the prolog's included.
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error>;
    /// Start is called for an element once its start tag is read, End
    /// when its end tag is (right after Start for a self-closing one).
    fn start(&mut self, n: Option<Node>) -> std::result::Result<(), gostd::Error>;
}

/// Scan tokenises src as Check does and reports each node to v, without
/// keeping a tree: memory is in the depth, not the size, so a caller can
/// build a view of a large part without holding its tree too. It accepts
/// what Check accepts; the fault reported for a document with several
/// may differ from Parse's.
pub fn scan(src: &[u8], v: &mut dyn Visitor) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// ScanString is Scan of the text src, without a copy.
pub fn scan_string(src: &'static str, v: &mut dyn Visitor) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// ParseFragment parses a sequence of elements and character data, such as
/// `<a:off x="0" y="0"/>`, into detached nodes ready to be inserted. The
/// fragment may use prefixes it does not declare; ns maps such a prefix ("" for
/// the default namespace) to the namespace URI it means. On insertion the
/// prefix is resolved against the declarations in scope at the insertion
/// point: an in-scope prefix bound to the same URI is reused, and otherwise a
/// declaration is added on the inserted element. A prefix that is neither in
/// ns nor declared in scope at the insertion point is an error. The nodes
/// keep ns, not a copy, until they are inserted: the caller must not
/// modify it meanwhile.
pub fn parse_fragment(b: &[u8], ns: &std::collections::BTreeMap<String, String>) -> std::result::Result<Vec<Node>, gostd::Error> {
    todo!()
}

/// maxSource is the largest input Parse takes: node offsets are int32.
pub(crate) const MAX_SOURCE: i64 = 2147483647;

/// off is an offset into a source no larger than maxSource, which every
/// entry point checks first.
pub(crate) fn off(i: i64) -> i32 {
    todo!()
}

pub(crate) struct Parser {
    pub(crate) src: String,
    /// shared by the nodes
    pub(crate) srcp: Rc<Source>,
    pub(crate) pos: i64,
    pub(crate) stack: Vec<Node>,
    /// slab holds the nodes of the tree being built (not when the parser
    /// only checks: those nodes are the visitor's).
    pub(crate) slab: Slab,
    /// tagAttrs are the attribute names of the start tag being read, to
    /// find duplicates, and tagNS its namespace declarations.
    pub(crate) tag_attrs: Vec<String>,
    pub(crate) tag_ns: Vec<NsDecl>,
    /// check builds no tree (Check): elements are checked for namespace
    /// well-formedness as they are read, in scopes, the stack's
    /// namespace scopes, and nothing is attached to its parent.
    pub(crate) check: bool,
    pub(crate) scopes: Vec<Rc<Scope>>,
    /// visit, when the parser only checks, is given every node (Scan).
    pub(crate) visit: Option<Box<dyn Visitor>>,
}

/// newParser returns a parser for source src ready to run.
pub(crate) fn new_parser(src: &str) -> Parser {
    todo!()
}

impl Parser {
    /// add attaches leaf c to parent, unless the parser only checks; then it
    /// gives c to the visitor, if any.
    pub(crate) fn add(&mut self, parent: Node, c: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// alloc returns a new zeroed node: from the slab when building a tree,
    /// alone when only checking.
    pub(crate) fn alloc(&mut self) -> Node {
        todo!()
    }

    /// node builds a parsed non-element node spanning [start, end).
    pub(crate) fn node(&mut self, kind: Kind, start: i64, end: i64) -> Node {
        todo!()
    }

    /// errorf returns a SyntaxError at byte offset off with the formatted message.
    pub(crate) fn errorf(&self, off: i64, msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// top returns the innermost open element, or doc when none is open.
    pub(crate) fn top(&self, doc: Node) -> Node {
        todo!()
    }
}

/// appendChild attaches c as the last child of parent.
pub(crate) fn append_child(parent: Node, c: Node) {
    todo!()
}

impl Parser {
    /// run tokenises the whole source building the tree or checking it, returning any syntax error.
    pub(crate) fn run(&mut self, doc: Node, fragment: bool) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// checkCharData validates references and the "]]>" ban in text.
    pub(crate) fn check_char_data(&self, off: i64, b: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// checkRefs returns a SyntaxError if text b contains an invalid reference.
    pub(crate) fn check_refs(&self, off: i64, b: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// checkDecl checks the pseudo-attributes of an XML declaration.
    pub(crate) fn check_decl(&self, off: i64, s: &str) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// scanDoctype returns the end of a DOCTYPE declaration starting at off,
    /// skipping quoted strings and an internal subset.
    pub(crate) fn scan_doctype(&self, off: i64) -> std::result::Result<i64, gostd::Error> {
        todo!()
    }

    /// readName reads a Name at p.pos.
    pub(crate) fn read_name(&mut self) -> std::result::Result<String, gostd::Error> {
        todo!()
    }

    /// skipSpace advances the parser position past whitespace.
    pub(crate) fn skip_space(&mut self) {
        todo!()
    }

    /// startTag parses the start tag at the parser position and returns any error.
    pub(crate) fn start_tag(&mut self, parent: Node) -> std::result::Result<(), gostd::Error> {
        todo!()
    }

    /// endTag parses the end tag at start and returns an error if it mismatches.
    pub(crate) fn end_tag(&mut self, start: i64) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
