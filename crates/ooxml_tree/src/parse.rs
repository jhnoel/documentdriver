use crate::*;
use gostd::fmt::q;
use gostd::strings::bytes::index_byte;
use gostd::{Error, Result};
use ooxml_xmlscan::{
    any_byte, decode_attr, invalid_char_at, invalid_char_at_bytes, is_space, valid_name,
    valid_q_name,
};
use std::borrow::Cow;
use std::cell::RefCell;
use std::collections::{BTreeMap, HashSet};
use std::rc::Rc;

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
        format!(
            "xml: line {} (offset {}): {}",
            self.line, self.offset, self.msg
        )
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
pub fn parse(src: &[u8]) -> Result<Document> {
    too_large(src.len(), "document")?;
    parse_string(keep(utf8(src)?.to_string()))
}

/// ParseString is Parse of the text src, which the tree keeps without a
/// copy: names, attribute values and text the tree returns are substrings
/// of it where they need no decoding.
pub fn parse_string(src: &'static str) -> Result<Document> {
    too_large(src.len(), "document")?;
    let source = new_source(src);
    let doc = document_node(new_node(), source);
    Parser::new(src, Mode::Tree { source, doc }).run(false)?;
    Ok(Document(doc))
}

/// Check reports whether b is a well-formed XML document, tokenising it as
/// Parse does but without keeping a tree: it holds only the open elements,
/// so checking a part costs memory in its depth, not its size. When b has
/// several faults, the one reported may differ from Parse's (namespace
/// faults are found as their element is read rather than after the whole
/// document).
pub fn check(b: &[u8]) -> Result<()> {
    too_large(b.len(), "document")?;
    Parser::new(utf8(b)?, Mode::Check).run(false)
}

/// Reports what [`parse_string`] would say of src's tokens: the same fault,
/// or Ok where it succeeds or finds only a namespace fault. Unlike
/// [`check`] it does not look at namespaces, so a namespace fault cannot
/// come before a later fault that parsing reports first. It keeps nothing.
pub fn check_tokens(src: &str) -> Result<()> {
    too_large(src.len(), "document")?;
    Parser::new(src, Mode::Tokens).run(false)
}

/// Visitor receives the nodes Scan reads, in document order. A node it is
/// given is not attached to a tree (parent is None and it has no children)
/// and is used again: it is valid until end returns for an element, and
/// until leaf returns for any other node. [`Node::keep_scanned`] makes one
/// to keep; names, values and text may be kept as they are. An error stops
/// the scan and is returned.
pub trait Visitor {
    /// Start is called for an element once its start tag is read, End
    /// when its end tag is (right after Start for a self-closing one).
    fn start(&mut self, n: Node) -> Result<()>;
    /// End is called for the node Start was called for.
    fn end(&mut self, n: Node) -> Result<()>;
    /// Leaf is called for every other node: text, CDATA, comment,
    /// processing instruction and doctype, the prolog's included.
    fn leaf(&mut self, n: Node) -> Result<()>;
}

/// Scan tokenises src as Check does and reports each node to v, without
/// keeping a tree: memory is in the depth, not the size, so a caller can
/// build a view of a large part without holding its tree too. It accepts
/// what Check accepts; the fault reported for a document with several
/// may differ from Parse's.
pub fn scan(src: &[u8], v: &mut dyn Visitor) -> Result<()> {
    too_large(src.len(), "document")?;
    scan_string(keep(utf8(src)?.to_string()), v)
}

/// ScanString is Scan of the text src, without a copy.
pub fn scan_string(src: &'static str, v: &mut dyn Visitor) -> Result<()> {
    too_large(src.len(), "document")?;
    let source = spare_source(src);
    let mut p = Parser::new(src, Mode::Scan { source, v });
    let res = p.run(false);
    for n in p.stack.into_iter().filter_map(|open| open.node) {
        give_back(n); // left open by an error
    }
    give_back_source(source);
    res
}

/// scan_borrowed is Scan of the text src, whose nodes borrow it: nothing of
/// src is kept once the scan is over.
pub fn scan_borrowed<'a>(src: &'a str, v: &mut dyn ScanVisitor<'a>) -> Result<()> {
    too_large(src.len(), "document")?;
    Parser::new(src, Mode::Borrowed(v)).run(false)
}

/// parse_string_within is [`parse_string`] of an element cut from a document
/// where ns, prefixes with their namespaces, are declared around it: its root
/// has those it does not declare itself. Nothing of them is copied, however
/// often it is called.
pub fn parse_string_within(
    src: &'static str,
    ns: &[(&'static str, &'static str)],
) -> Result<Document> {
    too_large(src.len(), "document")?;
    let source = new_source(src);
    let doc = document_node(new_node(), source);
    let mut p = Parser::new(src, Mode::Tree { source, doc });
    for &(prefix, uri) in ns {
        p.scopes.bind(prefix, Cow::Borrowed(uri));
    }
    p.run(false)?;
    let doc = Document(doc);
    if let Some(root) = doc.root().filter(|_| !ns.is_empty()) {
        root.set(F_DECLS, true);
        let mut decls = root.ext().ns.borrow_mut();
        for &(prefix, uri) in ns {
            if !decls.iter().any(|d| d.prefix == prefix) {
                decls.push(NsDecl { prefix, uri });
            }
        }
    }
    Ok(doc)
}

/// ParseFragment parses a sequence of elements and character data, such as
/// `<a:off x="0" y="0"/>`, into detached nodes ready to be inserted. The
/// fragment may use prefixes it does not declare; ns maps such a prefix ("" for
/// the default namespace) to the namespace URI it means. On insertion the
/// prefix is resolved against the declarations in scope at the insertion
/// point: an in-scope prefix bound to the same URI is reused, and otherwise a
/// declaration is added on the inserted element. A prefix that is neither in
/// ns nor declared in scope at the insertion point is an error.
pub fn parse_fragment(b: &[u8], ns: &BTreeMap<String, String>) -> Result<Vec<Node>> {
    too_large(b.len(), "fragment")?;
    let src = keep(utf8(b)?.to_string());
    let source = new_source(src);
    let holder = document_node(new_node(), source);
    let res = Parser::new(
        src,
        Mode::Tree {
            source,
            doc: holder,
        },
    )
    .run(true);
    if let Err(e) = res {
        give_back(holder);
        return Err(e);
    }
    let out = holder.children();
    let hints = if ns.is_empty() {
        None
    } else {
        Some(hints_of(ns))
    };
    for &c in &out {
        holder.unlink(c);
        if c.0.kind.get() == Kind::ElementNode && hints.is_some() {
            c.ext().ns_hints.replace(hints.clone());
        }
    }
    give_back(holder);
    Ok(out)
}

impl Node {
    /// keep_scanned returns a copy of n, a node scan gives a [`Visitor`],
    /// that stays valid.
    pub fn keep_scanned(self) -> Node {
        let (d, kept) = (self.0, new_node());
        let k = kept.0;
        k.src.set(d.src.get().map(|src| new_source(src.s.get())));
        if let Some(x) = d.x.get() {
            k.x.set(Some(Box::leak(Box::new(x.clone()))));
        }
        k.start.set(d.start.get());
        k.end.set(d.end.get());
        k.tag_len.set(d.tag_len.get());
        k.name_len.set(d.name_len.get());
        k.kind.set(d.kind.get());
        k.flags.set(d.flags.get());
        k.local.set(d.local.get());
        kept
    }
}

/// hints_of returns the namespace hints for ns. A caller gives the same map
/// for many fragments, so the last one's are kept.
fn hints_of(ns: &BTreeMap<String, String>) -> Rc<[NsDecl]> {
    type Last = (BTreeMap<String, String>, Rc<[NsDecl]>);
    thread_local!(static LAST: RefCell<Option<Last>> = const { RefCell::new(None) });
    LAST.with_borrow_mut(|last| {
        if let Some((of, hints)) = last
            && of == ns
        {
            return hints.clone();
        }
        let hints: Rc<[NsDecl]> = ns
            .iter()
            .map(|(p, uri)| NsDecl {
                prefix: intern(p),
                uri: intern(uri),
            })
            .collect();
        *last = Some((ns.clone(), hints.clone()));
        hints
    })
}

/// document_node makes n, a zeroed node, the document node of source.
fn document_node(n: Node, source: &'static Source) -> Node {
    n.0.src.set(Some(source));
    n.0.end.set(off(source.s.get().len()));
    n
}

/// too_large refuses a source longer than maxSource.
fn too_large(len: usize, what: &str) -> Result<()> {
    if len > MAX_SOURCE {
        return Err(Error::of(SyntaxError {
            offset: 0,
            line: 1,
            msg: format!("{what} larger than 2 GiB"),
        }));
    }
    Ok(())
}

/// utf8 returns b as text, or the error the first character XML refuses
/// gives when b is not valid UTF-8.
fn utf8(b: &[u8]) -> Result<&str> {
    std::str::from_utf8(b).map_err(|e| {
        let at = usize::try_from(invalid_char_at_bytes(b)).unwrap_or(e.valid_up_to());
        syntax_error(b, at, INVALID_CHAR)
    })
}

const INVALID_CHAR: &str = "invalid character or UTF-8 encoding";

/// syntax_error returns a SyntaxError at byte offset off of src.
fn syntax_error(src: &[u8], off: usize, msg: impl Into<String>) -> Error {
    let before = &src[..off.min(src.len())];
    let line = 1 + before.iter().filter(|&&c| c == b'\n').count();
    Error::of(SyntaxError {
        offset: off as i64,
        line: line as i64,
        msg: msg.into(),
    })
}

/// maxSource is the largest input Parse takes: node offsets are int32.
pub(crate) const MAX_SOURCE: usize = i32::MAX as usize;

/// off is an offset into a source no larger than maxSource, which every
/// entry point checks first.
pub(crate) fn off(i: usize) -> i32 {
    i as i32
}

/// What a parser does with the nodes it reads.
enum Mode<'a, 'v> {
    /// Attaches them below doc.
    Tree { source: &'static Source, doc: Node },
    /// Gives them to v: no tree is kept.
    Scan {
        source: &'static Source,
        v: &'v mut dyn Visitor,
    },
    /// Gives them to a visitor, as substrings of the source.
    Borrowed(&'v mut dyn ScanVisitor<'a>),
    /// Makes none.
    Check,
    /// Makes none, and leaves namespaces unchecked.
    Tokens,
}

/// An open element.
struct Open<'a> {
    name: &'a str,
    start: usize,
    /// None when the parser makes no nodes.
    node: Option<Node>,
    /// The end of its start tag, and whether that declares namespaces.
    tag_end: usize,
    decls: bool,
    /// The declarations in scope around it ([`Scopes::len`]).
    outer: usize,
}

struct Parser<'a, 'v> {
    src: &'a str,
    pos: usize,
    stack: Vec<Open<'a>>,
    mode: Mode<'a, 'v>,
    /// tagAttrs are the attributes of the start tag being read.
    tag_attrs: Vec<TagAttr<'a>>,
    /// Elements are checked for namespace well-formedness as they are read.
    scopes: Scopes<'a>,
    /// The first namespace fault of a tree, which a syntax error anywhere in
    /// the source goes before; nothing is checked after it.
    ns_err: Option<Error>,
}

/// The number of attributes above which a set finds the duplicate names.
const MANY_ATTRS: usize = 32;

/// XML whitespace.
const SPACE: [char; 4] = [' ', '\t', '\r', '\n'];

impl<'a, 'v> Parser<'a, 'v> {
    /// newParser returns a parser for source src ready to run.
    fn new(src: &'a str, mode: Mode<'a, 'v>) -> Self {
        Parser {
            src,
            pos: 0,
            stack: Vec::new(),
            mode,
            tag_attrs: Vec::new(),
            scopes: Scopes::default(),
            ns_err: None,
        }
    }

    /// leaf builds the non-element node spanning [start, end) and attaches
    /// it to the innermost open element, or gives it to the visitor.
    fn leaf(&mut self, kind: Kind, start: usize, end: usize) -> Result<()> {
        let fill = |n: Node, source| {
            n.0.kind.set(kind);
            n.0.src.set(Some(source));
            n.0.start.set(off(start));
            n.0.end.set(off(end));
            n
        };
        match &mut self.mode {
            Mode::Tree { source, doc } => {
                let parent = self.stack.last().and_then(|o| o.node).unwrap_or(*doc);
                append_child(parent, fill(new_node(), *source));
                Ok(())
            }
            Mode::Scan { source, v } => {
                let n = fill(new_node(), *source);
                let res = v.leaf(n);
                give_back(n);
                res
            }
            Mode::Borrowed(v) => v.leaf(ScanNode {
                src: self.src,
                kind,
                qname: "",
                start,
                end,
                tag_end: end,
                decls: false,
            }),
            Mode::Check | Mode::Tokens => Ok(()),
        }
    }

    /// errorf returns a SyntaxError at byte offset off with the message.
    fn errorf(&self, off: usize, msg: impl Into<String>) -> Error {
        syntax_error(self.src.as_bytes(), off, msg)
    }

    /// peek returns the byte at the parser position, 0 at the end.
    fn peek(&self) -> u8 {
        self.src.as_bytes().get(self.pos).copied().unwrap_or(0)
    }

    /// run tokenises the whole source building the tree or checking it, returning any syntax error.
    fn run(&mut self, fragment: bool) -> Result<()> {
        let src = self.src;
        // A leading BOM is a legal character, so InvalidCharAt accepts it.
        if let Ok(at) = usize::try_from(invalid_char_at(src)) {
            return Err(self.errorf(at, INVALID_CHAR));
        }
        let (mut saw_root, mut saw_doctype) = (false, false);
        while self.pos < src.len() {
            let start = self.pos;
            let at_top = self.stack.is_empty();
            let rest = &src[start..];
            let kind = match rest.as_bytes() {
                [b'<', b'?', ..] => {
                    self.pi(start, fragment)?;
                    continue;
                }
                [b'<', b'/', ..] => {
                    self.end_tag(start)?;
                    continue;
                }
                [b'<', b'!', ..] if rest.starts_with("<!--") => {
                    let Some(end) = rest[4..].find("--") else {
                        return Err(self.errorf(start, "unterminated comment"));
                    };
                    let end = end + start + 4;
                    if src.as_bytes().get(end + 2) != Some(&b'>') {
                        return Err(self.errorf(end, "\"--\" inside comment"));
                    }
                    self.pos = end + 3;
                    Kind::CommentNode
                }
                [b'<', b'!', ..] if rest.starts_with("<![CDATA[") => {
                    if at_top {
                        return Err(
                            self.errorf(start, "CDATA section outside the document element")
                        );
                    }
                    let Some(end) = rest[9..].find("]]>") else {
                        return Err(self.errorf(start, "unterminated CDATA section"));
                    };
                    self.pos = end + start + 12;
                    Kind::CDataNode
                }
                [b'<', b'!', ..] if rest.starts_with("<!DOCTYPE") => {
                    if !at_top || fragment || saw_root || saw_doctype {
                        return Err(self.errorf(start, "misplaced DOCTYPE"));
                    }
                    self.pos = self.scan_doctype(start)?;
                    saw_doctype = true;
                    Kind::DoctypeNode
                }
                [b'<', b'!', ..] => {
                    return Err(self.errorf(start, "unsupported markup declaration"));
                }
                [b'<', ..] => {
                    if at_top && !fragment && saw_root {
                        return Err(self.errorf(start, "more than one document element"));
                    }
                    self.start_tag(fragment)?;
                    saw_root |= at_top;
                    continue;
                }
                _ => {
                    let end = index_byte(rest.as_bytes(), b'<').map_or(src.len(), |i| start + i);
                    let text = &src[start..end];
                    if at_top && !fragment {
                        let t = if start == 0 {
                            text.strip_prefix(BOM).unwrap_or(text)
                        } else {
                            text
                        };
                        if !t.trim_start_matches(SPACE).is_empty() {
                            return Err(
                                self.errorf(start, "character data outside the document element")
                            );
                        }
                    } else {
                        self.check_char_data(start, text)?;
                    }
                    self.pos = end;
                    Kind::TextNode
                }
            };
            self.leaf(kind, start, self.pos)?;
        }
        if let Some(open) = self.stack.last() {
            return Err(self.errorf(open.start, format!("element <{}> not closed", open.name)));
        }
        if !fragment && !saw_root {
            return Err(self.errorf(src.len(), "no document element"));
        }
        self.ns_err.take().map_or(Ok(()), Err)
    }

    /// pi reads the processing instruction at start.
    fn pi(&mut self, start: usize, fragment: bool) -> Result<()> {
        let src = self.src;
        let Some(end) = src[start + 2..].find("?>") else {
            return Err(self.errorf(start, "unterminated processing instruction"));
        };
        let end = end + start + 4;
        let target = pi_target(&src[start..end]);
        if !valid_name(target) || target.contains(':') {
            return Err(self.errorf(
                start,
                format!("invalid processing instruction target {}", q(target)),
            ));
        }
        let body = &src[start + 2 + target.len()..end - 2];
        if !body.is_empty() && !is_space(body.as_bytes()[0]) {
            let msg = format!(
                "processing instruction target {} not followed by space",
                q(target)
            );
            return Err(self.errorf(start, msg));
        }
        if target.eq_ignore_ascii_case("xml") {
            let first = start == 0 || start == BOM.len() && src.starts_with(BOM);
            if target != "xml" || fragment || !first {
                return Err(self.errorf(start, "XML declaration not at start of document"));
            }
            self.check_decl(start, body)?;
        }
        self.leaf(Kind::PINode, start, end)?;
        self.pos = end;
        Ok(())
    }

    /// checkCharData validates references and the "]]>" ban in text.
    fn check_char_data(&self, off: usize, b: &str) -> Result<()> {
        let bytes = b.as_bytes();
        if !any_byte(bytes, |c| c == b']' || c == b'&') {
            return Ok(());
        }
        let mut from = 0;
        while let Some(i) = index_byte(&bytes[from..], b']') {
            let i = from + i;
            if bytes[i..].starts_with(b"]]>") {
                return Err(self.errorf(off + i, "\"]]>\" in character data"));
            }
            from = i + 1;
        }
        self.check_refs(off, b)
    }

    /// checkRefs returns a SyntaxError if text b contains an invalid reference.
    fn check_refs(&self, off: usize, b: &str) -> Result<()> {
        let mut from = 0;
        while let Some(i) = index_byte(&b.as_bytes()[from..], b'&') {
            let i = from + i;
            let Some(n) = ref_at(&b[i..]) else {
                return Err(self.errorf(off + i, "invalid or undefined reference"));
            };
            from = i + n;
        }
        Ok(())
    }

    /// checkDecl checks the pseudo-attributes of an XML declaration.
    fn check_decl(&self, off: usize, s: &str) -> Result<()> {
        let fail = |msg: String| Err(self.errorf(off, msg));
        let malformed = || self.errorf(off, "malformed XML declaration");
        let mut first = None;
        let mut s = s;
        loop {
            s = s.trim_start_matches(SPACE);
            if s.is_empty() {
                break;
            }
            let (name, rest) = s.split_once('=').ok_or_else(malformed)?;
            let name = name.trim_end_matches(SPACE);
            let rest = rest.trim_start_matches(SPACE);
            let quote = rest
                .chars()
                .next()
                .filter(|c| matches!(c, '"' | '\''))
                .ok_or_else(malformed)?;
            let (val, rest) = rest[1..].split_once(quote).ok_or_else(malformed)?;
            s = rest;
            first.get_or_insert(name);
            match name {
                "version" if !val.starts_with("1.") => {
                    return fail(format!("unsupported XML version {}", q(val)));
                }
                "encoding"
                    if !val.eq_ignore_ascii_case("UTF-8") && !val.eq_ignore_ascii_case("UTF8") =>
                {
                    return fail(format!(
                        "unsupported encoding {} (only UTF-8 is read)",
                        q(val)
                    ));
                }
                "standalone" if val != "yes" && val != "no" => {
                    return fail(format!("invalid standalone value {}", q(val)));
                }
                "version" | "encoding" | "standalone" => {}
                _ => return fail(format!("unknown XML declaration attribute {}", q(name))),
            }
        }
        if first != Some("version") {
            return fail("XML declaration without version".to_string());
        }
        Ok(())
    }

    /// scanDoctype returns the end of a DOCTYPE declaration starting at off,
    /// skipping quoted strings and an internal subset.
    fn scan_doctype(&self, off: usize) -> Result<usize> {
        let src = self.src.as_bytes();
        let mut depth = 0i64;
        let mut quote = 0;
        let mut i = off + 9;
        while i < src.len() {
            let c = src[i];
            match c {
                _ if quote != 0 => {
                    if c == quote {
                        quote = 0;
                    }
                }
                b'"' | b'\'' => quote = c,
                b'<' if depth > 0 && src[i..].starts_with(b"<!--") => {
                    let Some(end) = self.src[i + 4..].find("-->") else {
                        return Err(self.errorf(i, "unterminated comment in DOCTYPE"));
                    };
                    i += 4 + end + 2;
                }
                b'[' => depth += 1,
                b']' => depth -= 1,
                b'>' if depth == 0 => return Ok(i + 1),
                _ => {}
            }
            i += 1;
        }
        Err(self.errorf(off, "unterminated DOCTYPE"))
    }

    /// readName reads a Name at p.pos.
    fn read_name(&mut self) -> Result<&'a str> {
        let start = self.pos;
        let rest = &self.src.as_bytes()[start..];
        // A name of ASCII letters, digits, '-', '.', '_' and ':' is most
        // often decided without the tables.
        let (mut seen, mut colons, mut len) = (0, 0, 0);
        for &c in rest {
            let k = NAME_BYTES[usize::from(c)];
            if k == 0 {
                break;
            }
            seen |= k;
            colons += usize::from(k == 2);
            len += 1;
        }
        let plain = seen < 4;
        self.pos += len;
        let name = &self.src[start..self.pos];
        let valid = plain
            && matches!(name.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z' | b'_', .., c] if colons == 0 || colons == 1 && *c != b':');
        let valid = valid || matches!(name.as_bytes(), [b'a'..=b'z' | b'A'..=b'Z' | b'_']);
        if !valid && !valid_q_name(name) {
            return Err(self.errorf(start, format!("invalid name {}", q(name))));
        }
        Ok(name)
    }

    /// skipSpace advances the parser position past whitespace.
    fn skip_space(&mut self) {
        while is_space(self.peek()) {
            self.pos += 1;
        }
    }

    /// startTag parses the start tag at the parser position and returns any error.
    fn start_tag(&mut self, fragment: bool) -> Result<()> {
        let start = self.pos;
        self.pos += 1; // '<'
        let name = self.read_name()?;
        if self.stack.len() as i64 >= MAX_DEPTH {
            return Err(self.errorf(start, format!("elements nested more than {MAX_DEPTH} deep")));
        }
        self.tag_attrs.clear();
        let mut names = HashSet::new(); // of tag_attrs, when there are many
        let (mut decls, mut prefixed) = (0, 0);
        let self_close = loop {
            let ws_start = self.pos;
            self.skip_space();
            if self.pos >= self.src.len() {
                return Err(self.errorf(start, format!("unterminated start tag <{name}>")));
            }
            match self.peek() {
                b'>' => {
                    self.pos += 1;
                    break false;
                }
                b'/' => {
                    if self.src.as_bytes().get(self.pos + 1) != Some(&b'>') {
                        return Err(self.errorf(self.pos, format!("expected /> in <{name}>")));
                    }
                    self.pos += 2;
                    break true;
                }
                _ => {}
            }
            if ws_start == self.pos {
                return Err(self.errorf(
                    self.pos,
                    format!("missing whitespace before attribute in <{name}>"),
                ));
            }
            let name_start = self.pos;
            let aname = self.read_name()?;
            self.skip_space();
            if self.peek() != b'=' {
                return Err(self.errorf(self.pos, format!("expected = after attribute {aname}")));
            }
            self.pos += 1;
            self.skip_space();
            let quote = self.peek();
            if quote != b'"' && quote != b'\'' {
                return Err(self.errorf(
                    self.pos,
                    format!("expected quoted value for attribute {aname}"),
                ));
            }
            self.pos += 1;
            let src = self.src;
            let Some(len) = index_byte(&src.as_bytes()[self.pos..], quote) else {
                return Err(self.errorf(
                    self.pos,
                    format!("unterminated value for attribute {aname}"),
                ));
            };
            let raw = &src[self.pos..self.pos + len];
            if any_byte(raw.as_bytes(), |c| c == b'<' || c == b'&') {
                if let Some(i) = raw.find('<') {
                    return Err(
                        self.errorf(self.pos + i, format!("< in value of attribute {aname}"))
                    );
                }
                self.check_refs(self.pos, raw)?;
            }
            if self.tag_attrs.len() == MANY_ATTRS {
                names.extend(self.tag_attrs.iter().map(|a| a.name));
            }
            let dup = if self.tag_attrs.len() < MANY_ATTRS {
                self.tag_attrs.iter().any(|a| a.name == aname)
            } else {
                !names.insert(aname)
            };
            if dup {
                return Err(self.errorf(name_start, format!("duplicate attribute {aname}")));
            }
            if decl_of(aname).is_some() {
                decls += 1;
            } else {
                prefixed += usize::from(aname.bytes().any(|c| c == b':'));
            }
            self.tag_attrs.push(TagAttr { name: aname, raw });
            self.pos += len + 1;
        };
        let outer = self.scopes.len();
        if self.ns_err.is_none()
            && !matches!(self.mode, Mode::Tokens)
            && let Err(e) =
                self.scopes
                    .check_element(name, &self.tag_attrs, (decls, prefixed), fragment)
        {
            if !matches!(self.mode, Mode::Tree { .. }) {
                return Err(e);
            }
            self.ns_err = Some(e);
        }
        let end = self.pos;
        let fill = |n: Node, source: &'static Source| {
            let d = n.0;
            d.kind.set(Kind::ElementNode);
            d.src.set(Some(source));
            d.start.set(off(start));
            match u16::try_from(name.len()) {
                Ok(len) => {
                    d.name_len.set(len);
                    n.set_local(name);
                }
                Err(_) => n.set_name(&source.s.get()[start + 1..start + 1 + name.len()]),
            }
            n.set_tag_end(off(end));
            if self_close {
                n.set(F_SELF_CLOSE, true);
                d.end.set(off(end));
            }
            if decls > 0 {
                n.set(F_DECLS, true);
                let mut ns = n.ext().ns.borrow_mut();
                ns.reserve_exact(decls);
                ns.extend(
                    (AttrIter {
                        n: Some(n),
                        own: false,
                        pos: n.name_end(),
                    })
                    .filter_map(|a| {
                        Some(NsDecl {
                            prefix: decl_of(a.name)?,
                            uri: keep_cow(decode_attr(a.raw)),
                        })
                    }),
                );
            }
            n
        };
        let node = match &mut self.mode {
            Mode::Tree { source, doc } => {
                let parent = self.stack.last().and_then(|o| o.node).unwrap_or(*doc);
                let n = fill(new_node(), source);
                append_child(parent, n);
                Some(n)
            }
            Mode::Scan { source, v } => {
                let n = fill(new_node(), source);
                n.0.end.set(0); // Start sees no end yet, also of a self-closing element
                let mut res = v.start(n);
                if self_close && res.is_ok() {
                    n.0.end.set(off(end));
                    res = v.end(n);
                }
                if self_close || res.is_err() {
                    give_back(n);
                }
                res?;
                Some(n)
            }
            Mode::Borrowed(v) => {
                let n = ScanNode {
                    src: self.src,
                    kind: Kind::ElementNode,
                    qname: name,
                    start,
                    end,
                    tag_end: end,
                    decls: decls > 0,
                };
                v.start(n)?;
                if self_close {
                    v.end(n)?;
                }
                None
            }
            Mode::Check | Mode::Tokens => None,
        };
        if self_close {
            self.scopes.unwind(outer);
        } else {
            self.stack.push(Open {
                name,
                start,
                node,
                tag_end: end,
                decls: decls > 0,
                outer,
            });
        }
        Ok(())
    }

    /// endTag parses the end tag at start and returns an error if it mismatches.
    fn end_tag(&mut self, start: usize) -> Result<()> {
        self.pos += 2;
        // Most often the name of the innermost element, checked already.
        let rest = &self.src[self.pos..];
        let name = match self.stack.last() {
            Some(o)
                if rest
                    .strip_prefix(o.name)
                    .is_some_and(|r| r.starts_with('>')) =>
            {
                self.pos += o.name.len();
                o.name
            }
            _ => self.read_name()?,
        };
        self.skip_space();
        if self.peek() != b'>' {
            return Err(self.errorf(self.pos, format!("expected > in end tag </{name}>")));
        }
        self.pos += 1;
        let Some(open) = self.stack.pop() else {
            return Err(self.errorf(start, format!("unexpected end tag </{name}>")));
        };
        if open.name != name {
            let msg = format!("end tag </{name}> does not match <{}>", open.name);
            self.stack.push(open);
            return Err(self.errorf(start, msg));
        }
        self.scopes.unwind(open.outer);
        if let Mode::Borrowed(v) = &mut self.mode {
            return v.end(ScanNode {
                src: self.src,
                kind: Kind::ElementNode,
                qname: open.name,
                start: open.start,
                end: self.pos,
                tag_end: open.tag_end,
                decls: open.decls,
            });
        }
        let Some(n) = open.node else { return Ok(()) };
        n.0.end.set(off(self.pos));
        if let Mode::Scan { v, .. } = &mut self.mode {
            let res = v.end(n);
            give_back(n);
            res?;
        }
        Ok(())
    }
}

/// appendChild attaches c as the last child of parent.
fn append_child(parent: Node, c: Node) {
    parent.link(c, None);
}
