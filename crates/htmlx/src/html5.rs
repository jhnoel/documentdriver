use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// SyntaxError is a tokenizer parse error. Its message reproduces the Rust
/// Debug form of xmloxide's ParseDiagnostic, which docxdriver embeds in its
/// error text.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct SyntaxError {
    /// WHATWG error code, such as "eof-in-tag"
    pub code: String,
    /// 1-based line
    pub line: i64,
    /// 1-based column, counted in bytes as xmloxide counts it
    pub column: i64,
    /// byte offset into the input
    pub offset: i64,
}

impl gostd::ErrorValue for SyntaxError {
    fn message(&self) -> String {
        todo!()
    }
}

/// UnsupportedError reports HTML that docxdriver would accept by repairing
/// it in ways this parser does not reproduce, or an element whose parsing
/// rules are not implemented.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct UnsupportedError {
    pub msg: String,
    /// Off is the byte offset in the input near which the parser was when
    /// it refused (0 when the refusal is about the whole input).
    pub off: i64,
}

impl gostd::ErrorValue for UnsupportedError {
    fn message(&self) -> String {
        todo!()
    }
}

/// unsupportedElement returns an UnsupportedError naming the unsupported element.
pub(crate) fn unsupported_element(name: &str) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// unsupportedStructure returns an UnsupportedError with the formatted unsupported-structure message.
pub(crate) fn unsupported_structure(msg: impl Into<String>) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// Options configures ParseHTML.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Document parses a whole document rather than the contents of <body>.
    pub document: bool,
    /// SelfClosing names HTML elements for which <name/> is an empty element
    /// (HTML ignores the slash on non-void elements and leaves them open).
    pub self_closing: std::collections::BTreeMap<String, bool>,
    /// Strict is the contract's input policy (docs/contract.md, section 7):
    /// HTML5 syntax, strict meaning. Only the repairs that cannot change
    /// what the author wrote are applied: end tags HTML makes optional (p,
    /// li, dd, dt, td, th, tr and the table sections), void elements, and
    /// character references. Everything the lenient builder would ignore
    /// or invent is refused with an UnsupportedError: an end tag with no
    /// open element to close (including </p>, which HTML turns into an
    /// empty paragraph, and </br>, which it turns into a line break), an
    /// element left open at the end whose end tag is required, and
    /// comments, which nothing stores.
    pub strict: bool,
    /// Aside parses <aside> as a block container, as <div> is (the
    /// WHATWG rules for the two are the same). Without it <aside> is an
    /// unsupported element, as for every caller that does not lower it.
    pub aside: bool,
}

/// ParseHTML parses input as a whole document (opts.Document) or as the
/// contents of <body>, and returns the root html element. In a document the root
/// holds head and body (and any whitespace between them); in a fragment it
/// holds the parsed nodes.
pub fn parse_html(input: &str, opts: &Options) -> std::result::Result<Rc<Node>, gostd::Error> {
    todo!()
}

/// newBuilder returns a tree builder over input, in the initial mode for a
/// document and in body for a fragment.
pub(crate) fn new_builder(input: &str, opts: &Options) -> H5 {
    todo!()
}

impl H5 {
    /// result returns the root the builder built from input, or its first
    /// error: a tokenizer error placed in input as written, else the builder's.
    pub(crate) fn result(&self, input: &str) -> std::result::Result<Rc<Node>, gostd::Error> {
        todo!()
    }
}

/// originalOffset maps an offset into the newline-normalised input (CR and
/// CRLF become LF) back to the input. xmloxide reports the normalised offset
/// and counts lines over the original bytes, which misplaces errors after a
/// CR; Go reports the position in the input as written.
pub(crate) fn original_offset(input: &str, norm: i64) -> i64 {
    todo!()
}

/// byteOffsetToLineCol counts 1-based lines and byte columns up to offset,
/// as xmloxide does.
pub(crate) fn byte_offset_to_line_col(input: &str, offset: i64) -> (i64, i64) {
    todo!()
}

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub(crate) enum Hmode {
    #[default]
    HInitial = 0,
    HBeforeHTML = 1,
    HBeforeHead = 2,
    HInHead = 3,
    HAfterHead = 4,
    HInBody = 5,
    HText = 6,
    HAfterBody = 7,
    HAfterAfterBody = 8,
}

#[derive(Clone)]
pub(crate) struct H5 {
    pub(crate) tok: Rc<Tokenizer>,
    pub(crate) document: bool,
    pub(crate) self_close: std::collections::BTreeMap<String, bool>,
    pub(crate) strict: bool,
    pub(crate) aside: bool,
    pub(crate) quirks: bool,
    pub(crate) mode: Hmode,
    pub(crate) original_mode: Hmode,
    pub(crate) root: Option<Rc<Node>>,
    pub(crate) head: Option<Rc<Node>>,
    pub(crate) stack: Vec<Rc<Node>>,
    pub(crate) err: Option<gostd::Error>,
    /// pending character tokens
    pub(crate) text: TextBuf,
    pub(crate) text_target: Option<Rc<Node>>,
    /// cur is the token being processed, for the elements' spans.
    pub(crate) cur: Token,
    /// the nodes of the tree
    pub(crate) nodes: Slab<Node>,
    /// the first slices of children
    pub(crate) kids: Slab<Rc<Node>>,
}

impl H5 {
    /// failed reports whether the builder or tokenizer has already recorded an error.
    pub(crate) fn failed(&self) -> bool {
        todo!()
    }

    /// fail records the first builder error, filling an empty offset with the tokenizer position.
    pub(crate) fn fail(&mut self, err: &gostd::Error) {
        todo!()
    }

    /// run consumes tokens until failure or EOF, building the tree and checking strict unclosed elements.
    pub(crate) fn run(&mut self) {
        todo!()
    }
}

/// optionalEnd are the elements whose end tag HTML lets an author leave
/// out, so that the end of the input (or the next element) closes them.
pub(crate) static OPTIONAL_END: LazyLock<std::collections::BTreeMap<&'static str, bool>> = LazyLock::new(|| std::collections::BTreeMap::from([
    ("body", true),
    ("dd", true),
    ("dt", true),
    ("head", true),
    ("html", true),
    ("li", true),
    ("p", true),
    ("tbody", true),
    ("td", true),
    ("tfoot", true),
    ("th", true),
    ("thead", true),
    ("tr", true),
]));

impl H5 {
    /// current returns the innermost open element, or nil when the stack is empty.
    pub(crate) fn current(&self) -> Option<Rc<Node>> {
        todo!()
    }

    /// currentTag returns the innermost open tag name, or empty when the stack is empty.
    pub(crate) fn current_tag(&self) -> String {
        todo!()
    }

    /// pop removes the innermost open element from the stack, if any, and
    /// records its end (closed).
    pub(crate) fn pop(&mut self) {
        todo!()
    }

    /// flush appends the pending characters to the node they were inserted at.
    pub(crate) fn flush(&mut self) {
        todo!()
    }

    /// insertChar buffers a character for the current element, flushing when the target changes.
    pub(crate) fn insert_char(&mut self, r: char) {
        todo!()
    }

    /// chars routes the characters of a text token as char routes each one,
    /// stopping at the first failure as run does between character tokens. In
    /// body, where every character of a run is inserted at the same node, the
    /// rest of the run is buffered at once; s holds no NUL, the one character
    /// body drops.
    pub(crate) fn chars(&mut self, s: &str) {
        todo!()
    }

    /// insertText buffers s for the current element, flushing when the target
    /// changes, as insertChar does for each of its characters.
    pub(crate) fn insert_text(&mut self, s: &str) {
        todo!()
    }
}

/// isWS reports whether r is ASCII whitespace.
pub(crate) fn is_ws(r: char) -> bool {
    todo!()
}

impl H5 {
    /// char routes a character token to whitespace handling or body and text insertion by mode.
    pub(crate) fn char(&mut self, r: char) {
        todo!()
    }

    /// insertBodyChar buffers a body character, dropping null characters.
    pub(crate) fn insert_body_char(&mut self, r: char) {
        todo!()
    }

    /// insert creates and pushes an element under the current node unless the depth limit is exceeded.
    pub(crate) fn insert(&mut self, name: &str, attrs: &[Attr]) -> Rc<Node> {
        todo!()
    }

    /// insertVoid inserts an element and immediately pops it, leaving it as a leaf.
    pub(crate) fn insert_void(&mut self, name: &str, attrs: &[Attr]) {
        todo!()
    }

    /// mergeAttrs appends attributes not already present to n, doing nothing for nil n.
    pub(crate) fn merge_attrs(&self, n: Option<&Node>, attrs: &[Attr]) {
        todo!()
    }

    /// process dispatches a non-character token to the handler for the current insertion mode.
    pub(crate) fn process(&mut self, t: &Token) {
        todo!()
    }

    /// initial handles the first document token, setting quirks from the doctype or defaulting to quirky.
    pub(crate) fn initial(&mut self, t: &Token) {
        todo!()
    }

    /// newRoot creates the html root element and moves the builder to the before-head mode.
    pub(crate) fn new_root(&mut self, attrs: &[Attr]) {
        todo!()
    }
}

/// isHeadBodyHTMLBr reports whether name is head, body, html, or br.
pub(crate) fn is_head_body_html_br(name: &str) -> bool {
    todo!()
}

impl H5 {
    /// beforeHTML handles tokens before html, creating the root when necessary.
    pub(crate) fn before_html(&mut self, t: &Token) {
        todo!()
    }

    /// beforeHead handles tokens before head, creating the head element when necessary.
    pub(crate) fn before_head(&mut self, t: &Token) {
        todo!()
    }

    /// headStart handles the head-content start tags; it reports false for
    /// anything else.
    pub(crate) fn head_start(&mut self, t: &Token) -> bool {
        todo!()
    }

    /// rawText inserts an element and switches the tokenizer and builder to its raw-text mode.
    pub(crate) fn raw_text(&mut self, t: &Token, st: State) {
        todo!()
    }

    /// inHead handles a token inside head, inserting head content or leaving head.
    pub(crate) fn in_head(&mut self, t: &Token) {
        todo!()
    }

    /// afterHead handles a token after </head>, inserting body or routing head content back to head.
    pub(crate) fn after_head(&mut self, t: &Token) {
        todo!()
    }
}

/// isHeadContent reports whether name is an element that belongs in head.
pub(crate) fn is_head_content(name: &str) -> bool {
    todo!()
}

impl H5 {
    /// closed records the end of element n, which the token being processed
    /// closes (Node.End): just after that token when it is n's own end tag or
    /// the start tag that made n (a void or self-closing element), else -1.
    pub(crate) fn closed(&self, n: &Node) {
        todo!()
    }
}
