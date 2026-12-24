use crate::*;
use gostd::{Error, ErrorValue, Result, fmt};
use std::borrow::Cow;
use std::collections::{BTreeMap, HashMap, HashSet};
use std::rc::Rc;

// The HTML dialect: what docxdriver 0.5.2 accepts through xmloxide 0.4.3's
// WHATWG parser, for the element subset its HTML input lowers.
//
// The tokenizer (tokenizer.rs) is a port of xmloxide's, so parse_html fails
// exactly where docxdriver fails on a tokenizer error, with the same code
// and position. xmloxide records no tree-construction errors: docxdriver
// silently accepts every structural repair. The tree builder here applies
// the repairs of the specification that cannot change the meaning of the
// subset — optional end tags (p, li, td, th, tr, tbody/thead/tfoot, h1-h6),
// implied html/head/body and implied table sections and rows, ignored stray
// end tags, an empty <p> for a stray </p>, <image> as <img>, and closing
// all elements at the end of input — and rejects with an UnsupportedError
// the ones that move or duplicate content: misnested end tags, formatting
// elements left open across a block boundary (which the specification
// reopens), content foster-parented out of a table, and elements whose parsing
// rules are not ported (script, template, select, form controls, <math>
// and SVG, and the other special elements docx input never lowers).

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

impl ErrorValue for SyntaxError {
    fn message(&self) -> String {
        format!(
            "ParseDiagnostic {{ severity: Error, message: {}, location: SourceLocation {{ line: {}, column: {}, byte_offset: {} }} }}",
            fmt::q(&self.code),
            self.line,
            self.column,
            self.offset
        )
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

impl ErrorValue for UnsupportedError {
    fn message(&self) -> String {
        self.msg.clone()
    }
}

/// Returns an UnsupportedError naming the unsupported element.
pub(crate) fn unsupported_element(name: &str) -> UnsupportedError {
    UnsupportedError {
        msg: format!("unsupported HTML element <{name}>"),
        off: 0,
    }
}

/// Returns an UnsupportedError naming attribute attr of element name, which
/// nothing holds.
pub(crate) fn unknown_attribute(attr: &str, name: &str) -> UnsupportedError {
    UnsupportedError {
        msg: format!("unknown HTML attribute {attr} on <{name}>"),
        off: 0,
    }
}

/// Returns an UnsupportedError with the unsupported-structure message about `what`.
pub(crate) fn unsupported_structure(what: impl std::fmt::Display) -> UnsupportedError {
    UnsupportedError {
        msg: format!("unsupported HTML structure: {what}"),
        off: 0,
    }
}

/// Options configures ParseHTML.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Options {
    /// Document parses a whole document rather than the contents of <body>.
    pub document: bool,
    /// SelfClosing names HTML elements for which <name/> is an empty element
    /// (HTML ignores the slash on non-void elements and leaves them open).
    pub self_closing: BTreeMap<String, bool>,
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
    /// skip_text leaves the text nodes out of the tree, for a caller that
    /// needs only the elements and their offsets. Nothing else changes: text
    /// is refused where it is without the option.
    pub skip_text: bool,
}

/// ParseHTML parses input as a whole document (opts.document) or as the
/// contents of `<body>`, and returns the root html element. In a document the root
/// holds head and body (and any whitespace between them); in a fragment it
/// holds the parsed nodes. The caller has the only reference to the root.
pub fn parse_html(input: &str, opts: &Options) -> Result<Rc<Node>> {
    let normalized = normalize_newlines(input);
    let mut b = new_builder(&normalized, opts);
    b.run();
    b.result(input)
}

/// ParseHTML of bytes, which are refused when they are not valid UTF-8.
pub fn parse_html_bytes(input: &[u8], opts: &Options) -> Result<Rc<Node>> {
    match std::str::from_utf8(input) {
        Ok(input) => parse_html(input, opts),
        Err(_) => Err(Error::of(UnsupportedError {
            msg: "HTML input is not valid UTF-8".into(),
            off: 0,
        })),
    }
}

/// Returns a tree builder over `normalized` (`normalize_newlines` of the
/// input), in the initial mode for a document and in body for a fragment.
pub(crate) fn new_builder<'a>(normalized: &'a str, opts: &'a Options) -> H5<'a> {
    let mut b = H5 {
        tok: new_tokenizer(normalized),
        opts,
        quirks: false,
        mode: Mode::Initial,
        original_mode: Mode::Initial,
        head: None,
        stack: Vec::new(),
        err: None,
        text: TextBuf::default(),
        text_target: None,
        cur: CurToken::default(),
        nodes: Slab::default(),
        attr_names: HashMap::new(),
    };
    if !opts.document {
        let root = b.nodes.node(Node {
            tag: "html".into(),
            start: -1,
            end: -1,
            ..Node::default()
        });
        b.stack.push(root);
        b.mode = Mode::InBody;
    }
    b
}

/// Maps an offset into the newline-normalised input (CR and
/// CRLF become LF) back to the input. xmloxide reports the normalised offset
/// and counts lines over the original bytes, which misplaces errors after a
/// CR; this reports the position in the input as written.
fn original_offset(input: &str, norm: usize) -> usize {
    let input = input.as_bytes();
    let (mut i, mut j) = (0, 0);
    while i < input.len() && j < norm {
        if input[i] == b'\r' && input.get(i + 1) == Some(&b'\n') {
            i += 1;
        }
        i += 1;
        j += 1;
    }
    i
}

/// Counts 1-based lines and byte columns up to `offset`, as xmloxide does.
fn byte_offset_to_line_col(input: &str, offset: usize) -> (i64, i64) {
    let (mut line, mut col) = (1, 1);
    for b in input.bytes().take(offset) {
        if b == b'\n' {
            line += 1;
            col = 1;
        } else {
            col += 1;
        }
    }
    (line, col)
}

/// The insertion mode of the tree builder.
#[derive(Copy, Clone, Debug, PartialEq, Eq)]
pub(crate) enum Mode {
    Initial,
    BeforeHtml,
    BeforeHead,
    InHead,
    AfterHead,
    InBody,
    Text,
    AfterBody,
    AfterAfterBody,
}

/// What the spans of elements need of the token being processed.
#[derive(Default)]
struct CurToken {
    kind: TokenKind,
    name: String,
    start: i64,
    end: i64,
}

/// The tree builder. Elements are indexes into `nodes`.
pub(crate) struct H5<'a> {
    pub(crate) tok: Tokenizer<'a>,
    pub(crate) opts: &'a Options,
    pub(crate) quirks: bool,
    pub(crate) mode: Mode,
    original_mode: Mode,
    head: Option<usize>,
    /// The open elements, the root first.
    pub(crate) stack: Vec<usize>,
    err: Option<UnsupportedError>,

    /// The pending character tokens and the element they go into.
    text: TextBuf<'a>,
    text_target: Option<usize>,
    /// The token being processed, for the elements' spans.
    cur: CurToken,

    /// The nodes of the tree; the root is the first.
    pub(crate) nodes: Slab,
    /// The attribute names of the elements `merge_attrs` added to.
    attr_names: HashMap<usize, HashSet<Cow<'static, str>>>,
}

impl<'a> H5<'a> {
    /// Returns the root the builder built from `input`, or its first
    /// error: a tokenizer error placed in `input` as written, else the builder's.
    pub(crate) fn result(self, input: &str) -> Result<Rc<Node>> {
        if let Some(e) = self.tok.err {
            let offset = original_offset(input, e.span);
            let (line, column) = byte_offset_to_line_col(input, offset);
            return Err(Error::of(SyntaxError {
                code: e.code.into(),
                line,
                column,
                offset: offset as i64,
            }));
        }
        if let Some(e) = self.err {
            return Err(Error::of(e));
        }
        let implied = || {
            Rc::new(Node {
                tag: "html".into(),
                start: -1,
                end: -1,
                ..Node::default()
            })
        };
        Ok(self.nodes.finish().unwrap_or_else(implied))
    }

    /// Reports whether the builder or tokenizer has already recorded an error.
    pub(crate) fn failed(&self) -> bool {
        self.err.is_some() || self.tok.err.is_some()
    }

    /// Records the first builder error, filling an empty offset with the tokenizer position.
    pub(crate) fn fail(&mut self, mut err: UnsupportedError) {
        if self.err.is_none() {
            if err.off == 0 {
                err.off = self.tok.pos as i64;
            }
            self.err = Some(err);
        }
    }

    /// Consumes tokens until failure or the end of input, building the tree and checking strict unclosed elements.
    pub(crate) fn run(&mut self) {
        self.run_over(Tokenizer::next_token);
    }

    /// `run` over the tokens `next` returns.
    pub(crate) fn run_over(&mut self, next: impl Fn(&mut Tokenizer<'a>) -> Token<'a>) {
        while !self.failed() {
            let mut t = next(&mut self.tok);
            self.cur.kind = t.kind;
            self.cur.name.clear();
            self.cur.name.push_str(&t.name);
            self.cur.start = t.start;
            self.cur.end = t.end;
            if let Some(d) = &self.tok.duplicate {
                let msg = format!("duplicate HTML attribute {d}; write it once");
                self.fail(UnsupportedError { msg, off: 0 });
                return;
            }
            match t.kind {
                TokenKind::Char => {
                    self.char(t.r);
                    continue;
                }
                TokenKind::Text => {
                    self.chars(t.data);
                    continue;
                }
                TokenKind::Comment => {
                    if self.opts.strict {
                        self.fail(unsupported_structure(
                            "a comment; nothing stores comments, remove it",
                        ));
                        return;
                    }
                    continue; // dropped in every mode; text around it stays one node
                }
                _ => {}
            }
            self.flush();
            self.process(&mut t);
            if t.kind == TokenKind::Eof {
                break;
            }
        }
        self.flush();
        if self.opts.strict && !self.failed() {
            let unclosed = self
                .stack
                .iter()
                .map(|&n| &self.nodes.get(n).tag)
                .find(|tag| !optional_end(tag));
            if let Some(tag) = unclosed {
                self.fail(unsupported_structure(format_args!("<{tag}> is not closed")));
            }
        }
    }

    /// Returns the tag of the open element at `i` of the stack.
    pub(crate) fn tag_at(&self, i: usize) -> &str {
        &self.nodes.get(self.stack[i]).tag
    }

    /// Returns the innermost open tag name, or empty when the stack is empty.
    pub(crate) fn current_tag(&self) -> &str {
        self.stack.last().map_or("", |&n| &self.nodes.get(n).tag)
    }

    /// Removes the innermost open element from the stack, if any, and
    /// records its end (closed).
    pub(crate) fn pop(&mut self) {
        if let Some(n) = self.stack.pop() {
            self.closed(n);
        }
    }

    /// Appends the pending characters to the node they were inserted at.
    fn flush(&mut self) {
        let s = self.text.as_str();
        let Some(t) = self.text_target.filter(|_| !s.is_empty()) else {
            return;
        };
        let tag = &self.nodes.get(t).tag;
        if is_table_section(tag) && !s.trim_start_matches(is_ws).is_empty() {
            let what =
                format!("text directly inside <{tag}> (docxdriver moves it before the table)");
            self.fail(unsupported_structure(what));
        } else if !self.opts.skip_text {
            self.nodes.append_text(t, s, self.tok.pos as i64);
        }
        self.text.reset();
    }

    /// Makes the current element the one characters are buffered for,
    /// flushing those buffered for another.
    fn target_current(&mut self) {
        let t = self.stack.last().copied();
        if t != self.text_target {
            self.flush();
            self.text_target = t;
        }
    }

    /// Buffers a character for the current element.
    fn insert_char(&mut self, r: char) {
        self.target_current();
        self.text.append_rune(r);
    }

    /// Routes the characters of a text token as `char` routes each one,
    /// stopping at the first failure as `run` does between character tokens. In
    /// body, where every character of a run is inserted at the same node, the
    /// rest of the run is buffered at once; `s` holds no NUL, the one character
    /// body drops.
    fn chars(&mut self, s: &'a str) {
        for (i, r) in s.char_indices() {
            if self.failed() {
                return;
            }
            if self.mode == Mode::InBody {
                self.target_current();
                self.text.append_string(&s[i..]);
                return;
            }
            self.char(r);
        }
    }

    /// Routes a character token to whitespace handling or body and text insertion by mode.
    fn char(&mut self, r: char) {
        match self.mode {
            Mode::Initial | Mode::BeforeHtml | Mode::BeforeHead if is_ws(r) => return,
            Mode::InHead | Mode::AfterHead if is_ws(r) => return self.insert_char(r),
            Mode::Text => return self.insert_char(r),
            Mode::AfterAfterBody | Mode::AfterBody if is_ws(r) => return self.insert_body_char(r),
            Mode::InBody => return self.insert_body_char(r),
            _ => {}
        }
        self.flush();
        self.process(&mut Token {
            kind: TokenKind::Char,
            r,
            ..Token::default()
        });
    }

    /// Buffers a body character, dropping null characters.
    pub(crate) fn insert_body_char(&mut self, r: char) {
        if r != '\0' {
            // (The tokenizer has already failed on a null.)
            self.insert_char(r);
        }
    }

    /// Creates and pushes an element under the current node unless the depth limit is exceeded.
    pub(crate) fn insert(&mut self, name: Cow<'static, str>, attrs: Vec<Attr>) -> usize {
        let from_tag = self.cur.kind == TokenKind::StartTag && self.cur.name == name;
        let start = if from_tag { self.cur.start } else { -1 };
        let off = self.tok.pos as i64;
        let n = self.nodes.node(Node {
            tag: name,
            attrs,
            off,
            start,
            end: -1,
            ..Node::default()
        });
        if self.stack.len() as i64 >= MAX_DEPTH {
            self.fail(UnsupportedError {
                msg: format!("HTML nesting exceeds {MAX_DEPTH} elements"),
                off: 0,
            });
            return n;
        }
        if let Some(&p) = self.stack.last() {
            self.nodes.append_kid(p, n);
        }
        self.stack.push(n);
        n
    }

    /// Inserts an element and immediately pops it, leaving it as a leaf.
    pub(crate) fn insert_void(&mut self, name: Cow<'static, str>, attrs: Vec<Attr>) {
        self.insert(name, attrs);
        self.pop();
    }

    /// Appends the attributes whose names `n` does not have yet to it.
    pub(crate) fn merge_attrs(&mut self, n: usize, attrs: Vec<Attr>) {
        let node = self.nodes.get_mut(n);
        let names = self
            .attr_names
            .entry(n)
            .or_insert_with(|| node.attrs.iter().map(|a| a.name.clone()).collect());
        node.attrs
            .extend(attrs.into_iter().filter(|a| names.insert(a.name.clone())));
    }

    /// `merge_attrs` into the root html element.
    pub(crate) fn merge_root_attrs(&mut self, attrs: Vec<Attr>) {
        self.merge_attrs(0, attrs);
    }

    /// Dispatches a non-character token to the handler for the current insertion mode.
    pub(crate) fn process(&mut self, t: &mut Token<'a>) {
        if self.failed() {
            return;
        }
        match self.mode {
            Mode::Initial => self.initial(t),
            Mode::BeforeHtml => self.before_html(t),
            Mode::BeforeHead => self.before_head(t),
            Mode::InHead => self.in_head(t),
            Mode::AfterHead => self.after_head(t),
            Mode::InBody => self.in_body(t),
            Mode::Text => {
                if matches!(t.kind, TokenKind::EndTag | TokenKind::Eof) {
                    self.pop();
                    self.mode = self.original_mode;
                    if t.kind == TokenKind::Eof {
                        self.process(t);
                    }
                }
            }
            Mode::AfterBody if t.kind == TokenKind::EndTag && t.name == "html" => {
                self.mode = Mode::AfterAfterBody;
            }
            Mode::AfterBody | Mode::AfterAfterBody => match t.kind {
                TokenKind::Comment | TokenKind::Doctype | TokenKind::Eof => {}
                TokenKind::StartTag if t.name == "html" => self.in_body(t),
                _ => {
                    self.mode = Mode::InBody;
                    self.process(t);
                }
            },
        }
    }

    /// Handles the first document token, setting quirks from the doctype or defaulting to quirky.
    fn initial(&mut self, t: &mut Token<'a>) {
        match t.kind {
            TokenKind::Comment => {}
            TokenKind::Doctype => {
                self.quirks = t.force_quirks || !ascii::equal_fold(&t.name, "html");
                self.mode = Mode::BeforeHtml;
            }
            _ => {
                self.quirks = true;
                self.mode = Mode::BeforeHtml;
                self.process(t);
            }
        }
    }

    /// Creates the html root element and moves the builder to the before-head mode.
    fn new_root(&mut self, attrs: Vec<Attr>) {
        let from_tag = self.cur.kind == TokenKind::StartTag && self.cur.name == "html";
        let start = if from_tag { self.cur.start } else { -1 };
        let root = self.nodes.node(Node {
            tag: "html".into(),
            attrs,
            start,
            end: -1,
            ..Node::default()
        });
        self.stack = vec![root];
        self.mode = Mode::BeforeHead;
    }

    /// Handles tokens before html, creating the root when necessary.
    fn before_html(&mut self, t: &mut Token<'a>) {
        match t.kind {
            TokenKind::Comment | TokenKind::Doctype => {}
            TokenKind::StartTag if t.name == "html" => self.new_root(std::mem::take(&mut t.attrs)),
            TokenKind::EndTag if !is_head_body_html_br(&t.name) => {}
            _ => {
                self.new_root(Vec::new());
                self.process(t);
            }
        }
    }

    /// Handles tokens before head, creating the head element when necessary.
    fn before_head(&mut self, t: &mut Token<'a>) {
        match t.kind {
            TokenKind::Comment | TokenKind::Doctype => {}
            TokenKind::StartTag if t.name == "html" => {
                self.merge_root_attrs(std::mem::take(&mut t.attrs))
            }
            TokenKind::StartTag if t.name == "head" => {
                self.head = Some(self.insert("head".into(), std::mem::take(&mut t.attrs)));
                self.mode = Mode::InHead;
            }
            TokenKind::EndTag if !is_head_body_html_br(&t.name) => {}
            _ => {
                self.head = Some(self.insert("head".into(), Vec::new()));
                self.mode = Mode::InHead;
                self.process(t);
            }
        }
    }

    /// Handles the head-content start tags; it reports false for
    /// anything else.
    fn head_start(&mut self, t: &mut Token<'a>) -> bool {
        match &*t.name {
            "meta" | "link" | "base" => {
                self.insert_void(t.name.clone(), std::mem::take(&mut t.attrs))
            }
            "title" => self.raw_text(t, State::RcData),
            "style" => self.raw_text(t, State::RawText),
            "script" | "template" | "noscript" | "noframes" | "basefont" | "bgsound" => {
                self.fail(unsupported_element(&t.name));
            }
            _ => return false,
        }
        true
    }

    /// Inserts an element and switches the tokenizer and builder to its raw-text mode.
    pub(crate) fn raw_text(&mut self, t: &mut Token<'a>, st: State) {
        self.insert(t.name.clone(), std::mem::take(&mut t.attrs));
        self.tok.state = st;
        self.tok.set_last_start_tag(&t.name);
        self.original_mode = self.mode;
        self.mode = Mode::Text;
    }

    /// Handles a token inside head, inserting head content or leaving head.
    fn in_head(&mut self, t: &mut Token<'a>) {
        match t.kind {
            TokenKind::Comment | TokenKind::Doctype => return,
            TokenKind::StartTag => {
                if t.name == "html" {
                    return self.merge_root_attrs(std::mem::take(&mut t.attrs));
                }
                if t.name == "head" || self.head_start(t) {
                    return;
                }
            }
            TokenKind::EndTag => {
                if t.name == "head" {
                    self.pop();
                    self.mode = Mode::AfterHead;
                    return;
                }
                if !matches!(&*t.name, "body" | "html" | "br") {
                    return;
                }
            }
            _ => {}
        }
        self.pop();
        self.mode = Mode::AfterHead;
        self.process(t);
    }

    /// Handles a token after </head>, inserting body or routing head content back to head.
    fn after_head(&mut self, t: &mut Token<'a>) {
        match t.kind {
            TokenKind::Comment | TokenKind::Doctype => return,
            TokenKind::StartTag => match &*t.name {
                "html" => return self.merge_root_attrs(std::mem::take(&mut t.attrs)),
                "body" => {
                    self.insert("body".into(), std::mem::take(&mut t.attrs));
                    self.mode = Mode::InBody;
                    return;
                }
                "frameset" => return self.fail(unsupported_element(&t.name)),
                name if is_head_content(name) => {
                    // Head content after </head> goes back into the head.
                    self.stack.extend(self.head);
                    self.head_start(t);
                    if let Some(i) = self.stack.iter().position(|&n| Some(n) == self.head) {
                        self.stack.remove(i);
                    }
                    return;
                }
                "head" => return,
                _ => {}
            },
            TokenKind::EndTag if !matches!(&*t.name, "body" | "html" | "br") => return,
            _ => {}
        }
        self.insert("body".into(), Vec::new());
        self.mode = Mode::InBody;
        self.process(t);
    }

    /// Records the end of element `n`, which the token being processed
    /// closes (`Node::end`): just after that token when it is `n`'s own end tag or
    /// the start tag that made `n` (a void or self-closing element), else -1.
    pub(crate) fn closed(&mut self, n: usize) {
        let t = &self.cur;
        let node = self.nodes.get_mut(n);
        node.end = match t.kind {
            TokenKind::EndTag if t.name == node.tag => t.end,
            TokenKind::StartTag if node.start >= 0 && node.start == t.start => t.end,
            _ => -1,
        };
    }
}

/// Reports whether HTML lets an author leave the end tag of `name`
/// out, so that the end of the input (or the next element) closes it.
fn optional_end(name: &str) -> bool {
    matches!(
        name,
        "html"
            | "head"
            | "body"
            | "p"
            | "li"
            | "dd"
            | "dt"
            | "td"
            | "th"
            | "tr"
            | "tbody"
            | "thead"
            | "tfoot"
    )
}

/// Reports whether `r` is ASCII whitespace.
fn is_ws(r: char) -> bool {
    matches!(r, ' ' | '\t' | '\n' | '\x0c' | '\r')
}

/// Reports whether `name` is head, body, html, or br.
fn is_head_body_html_br(name: &str) -> bool {
    matches!(name, "head" | "body" | "html" | "br")
}

/// Reports whether `name` is an element that belongs in head.
fn is_head_content(name: &str) -> bool {
    matches!(
        name,
        "base"
            | "basefont"
            | "bgsound"
            | "link"
            | "meta"
            | "noframes"
            | "script"
            | "style"
            | "template"
            | "title"
    )
}
