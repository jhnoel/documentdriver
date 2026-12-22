use crate::*;
use gostd::strings::{self, same};
use ooxml_tree::{Kind, Node};
use std::borrow::Cow;
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Deref;
use std::rc::Rc;

// The parts are read with the engine's tokenizer (internal/ooxml/tree) and
// resolved into the small namespace-aware view below. docxdriver read them
// with its own quick-xml parser; parse reproduces that parser's verdicts
// and its short error categories, which become "xml: ..." findings (see
// xmlerr.rs for the mapping and the cases it cannot reproduce).

pub(crate) const XMLNS_NS: &str = "http://www.w3.org/2000/xmlns/";

/// qn is a resolved name: namespace, local part and the prefix written.
/// A view interns them, so its elements and attributes share a few dozen.
#[derive(Clone, Debug, Default)]
pub(crate) struct Qn {
    /// id numbers the view's names from 0.
    pub(crate) id: u32,
    /// w reports whether ns is W_NS.
    pub(crate) w: bool,
    pub(crate) ns: String,
    pub(crate) local: String,
    pub(crate) prefix: String,
}

/// attribute is one attribute of an element; it derefs to its name.
#[derive(Clone, Debug)]
pub(crate) struct Attribute {
    pub(crate) qn: Rc<Qn>,
    pub(crate) value: Cow<'static, str>,
}

impl Deref for Attribute {
    type Target = Qn;
    fn deref(&self) -> &Qn {
        &self.qn
    }
}

/// decl is a namespace declaration; "" is the default namespace's prefix.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct Decl {
    pub(crate) prefix: &'static str,
    pub(crate) uri: Rc<str>,
}

/// textRun is character data in an element (text and CDATA, references
/// decoded, line ends normalised), owner the element's index. A
/// document's runs are in document order, so a subtree's are the runs
/// between its element's t0 and t1.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct TextRun {
    pub(crate) s: Cow<'static, str>,
    pub(crate) owner: i32,
}

/// none is the index of no element.
pub(crate) const NONE: i32 = -1;

/// element is a namespace-resolved element of a document's view; it derefs
/// to its name. Elements refer to each other and to their character data by
/// index. Comments and processing instructions are not kept: no check reads
/// them.
pub(crate) struct Element {
    pub(crate) qn: Rc<Qn>,
    /// doc is the element's document. The two refer to each other: the view
    /// goes when Document::clear is called.
    pub(crate) doc: Rc<Document>,
    /// index is the element's position in its document's elements in
    /// document order: the identity findings are located by. end is one
    /// past its last descendant's, so its subtree is [index, end).
    pub(crate) index: i32,
    pub(crate) end: Cell<i32>,
    /// parent, first (child) and next (sibling) are element indices, or
    /// none.
    pub(crate) parent: i32,
    pub(crate) first: Cell<i32>,
    pub(crate) next: Cell<i32>,
    /// attributes are the element's, namespace declarations excepted.
    pub(crate) attributes: Vec<Attribute>,
    /// The character data of the subtree is doc.texts[t0:t1].
    pub(crate) t0: i32,
    pub(crate) t1: Cell<i32>,
    /// decls are the namespace declarations on the element.
    pub(crate) decls: Vec<Decl>,
}

impl Deref for Element {
    type Target = Qn;
    fn deref(&self) -> &Qn {
        &self.qn
    }
}

/// document is a parsed part: every element in document order, the root
/// first.
#[derive(Default)]
pub(crate) struct Document {
    pub(crate) els: RefCell<Vec<Rc<Element>>>,
    pub(crate) texts: RefCell<Vec<TextRun>>,
    /// starts are the byte offsets in the part of the elements, by index,
    /// when the part was parsed as it is (None when parsing had to rewrite
    /// it: transcoded, or a fault corrected).
    pub(crate) starts: RefCell<Option<Rc<Vec<i64>>>>,
}

impl Document {
    /// root is the root element, which every parsed part has.
    pub(crate) fn root(&self) -> Option<Rc<Element>> {
        self.el(0)
    }

    /// el returns the element at index i, or nil for none.
    pub(crate) fn el(&self, i: i32) -> Option<Rc<Element>> {
        self.at(i64::from(i))
    }

    /// at returns the element at index i, or nil when there is none.
    pub(crate) fn at(&self, i: i64) -> Option<Rc<Element>> {
        let i = usize::try_from(i).ok()?;
        self.els.borrow().get(i).cloned()
    }

    /// size is the number of elements.
    pub(crate) fn size(&self) -> i64 {
        self.els.borrow().len() as i64
    }

    /// elements yields every element in document order.
    pub(crate) fn elements(&self) -> impl Iterator<Item = Rc<Element>> + '_ {
        (0..self.size()).filter_map(move |i| self.at(i))
    }

    /// clear drops the elements and texts. The elements hold the document,
    /// so without it none of them ever goes.
    pub(crate) fn clear(&self) {
        self.els.take();
        self.texts.take();
    }

    /// element_starts returns the elements' byte offsets in the part, or
    /// None when parsing rewrote the part.
    pub(crate) fn element_starts(&self) -> Option<Rc<Vec<i64>>> {
        self.starts.borrow().clone()
    }
}

impl Element {
    /// up is the parent element, or nil for the root.
    pub(crate) fn up(&self) -> Option<Rc<Element>> {
        self.doc.el(self.parent)
    }

    /// firstEl is the first element child, or nil.
    pub(crate) fn first_el(&self) -> Option<Rc<Element>> {
        self.doc.el(self.first.get())
    }

    /// nextEl is the next element sibling, or nil.
    pub(crate) fn next_el(&self) -> Option<Rc<Element>> {
        self.doc.el(self.next.get())
    }

    /// attrs returns the element's attributes, namespace declarations
    /// excepted, in document order.
    pub(crate) fn attrs(&self) -> &[Attribute] {
        &self.attributes
    }

    /// is reports whether e is the element ns:local.
    pub(crate) fn is(&self, ns: &str, local: &str) -> bool {
        same(&self.local, local) && same(&self.ns, ns)
    }

    /// attr returns e's attribute ns:local and whether it exists.
    pub(crate) fn attr(&self, ns: &str, local: &str) -> Option<&str> {
        self.attributes
            .iter()
            .find(|a| same(&a.local, local) && same(&a.ns, ns))
            .map(|a| &*a.value)
    }

    /// attrOr returns the attribute's value, or "" when it is absent.
    pub(crate) fn attr_or(&self, ns: &str, local: &str) -> &str {
        self.attr(ns, local).unwrap_or("")
    }

    /// firstChild returns e's first child element ns:local, or nil.
    pub(crate) fn first_child(&self, ns: &str, local: &str) -> Option<Rc<Element>> {
        let mut c = self.first_el();
        while let Some(e) = c {
            if e.is(ns, local) {
                return Some(e);
            }
            c = e.next_el();
        }
        None
    }

    /// lookupPrefix returns the namespace prefix resolves to where e is in
    /// scope; an empty binding (xmlns="") counts as none.
    pub(crate) fn lookup_prefix(&self, prefix: &str) -> Option<Rc<str>> {
        resolve_prefix(&self.decls, || self.up(), prefix)
    }

    /// text returns the concatenated character data of e's subtree.
    pub(crate) fn text(&self) -> String {
        let texts = self.doc.texts.borrow();
        texts
            .get(self.t0 as usize..self.t1.get() as usize)
            .unwrap_or(&[])
            .iter()
            .map(|t| &*t.s)
            .collect()
    }

    /// hasText reports whether e has character data that is not all white
    /// space directly in it.
    pub(crate) fn has_text(&self) -> bool {
        let texts = self.doc.texts.borrow();
        let own = texts
            .get(self.t0 as usize..self.t1.get() as usize)
            .unwrap_or(&[]);
        own.iter()
            .any(|t| t.owner == self.index && !t.s.trim().is_empty())
    }
}

/// resolve_prefix resolves prefix on an element with declarations decls and
/// the parent up returns.
fn resolve_prefix(
    decls: &[Decl],
    up: impl FnOnce() -> Option<Rc<Element>>,
    prefix: &str,
) -> Option<Rc<str>> {
    if prefix == "xml" {
        return Some(Rc::from(ooxml_tree::XML_NAMESPACE));
    }
    let find = |decls: &[Decl]| {
        decls
            .iter()
            .find(|d| d.prefix == prefix)
            .map(|d| d.uri.clone())
    };
    let mut found = find(decls);
    if found.is_none() {
        let mut n = up();
        while let Some(e) = n {
            found = find(&e.decls);
            if found.is_some() {
                break;
            }
            n = e.up();
        }
    }
    found.filter(|uri| !uri.is_empty())
}

/// decodeXML decodes a part to UTF-8 text. OPC requires UTF-8 or UTF-16,
/// and the declaration must agree with the bytes. The error is the
/// category docxdriver reports. UTF-8 is returned as it is, not copied.
pub(crate) fn decode_xml(b: &[u8]) -> std::result::Result<Cow<'_, str>, String> {
    let utf8 = |b| std::str::from_utf8(b).map_err(|_| "invalid UTF-8".to_string());
    let (text, detected) = match b {
        [0xEF, 0xBB, 0xBF, rest @ ..] => (Cow::Borrowed(utf8(rest)?), "utf-8"),
        [0xFF, 0xFE, body @ ..] | [0xFE, 0xFF, body @ ..] => {
            let little = b[0] == 0xFF;
            if body.len() % 2 != 0 {
                return Err("invalid UTF-16".to_string());
            }
            let units = body.chunks_exact(2).map(|p| {
                if little {
                    u16::from_le_bytes([p[0], p[1]])
                } else {
                    u16::from_be_bytes([p[0], p[1]])
                }
            });
            let Some(s) = decode_utf16(units) else {
                return Err("invalid UTF-16".to_string());
            };
            (Cow::Owned(s), "utf-16")
        }
        [0, _, ..] | [_, 0, ..] => return Err("UTF-16 without a byte order mark".to_string()),
        _ => (Cow::Borrowed(utf8(b)?), "utf-8"),
    };
    if let Some(declared) = declared_encoding(&text) {
        let declared = strings::to_lower(declared); // ASCII lowercase, as docxdriver
        let family = match declared.as_str() {
            "utf-8" | "utf8" => "utf-8",
            "utf-16" | "utf-16le" | "utf-16be" => "utf-16",
            _ => return Err(format!("declares encoding {declared}, not UTF-8 or UTF-16")),
        };
        if family != detected {
            return Err(format!("declares encoding {declared} but is {detected}"));
        }
    }
    Ok(text)
}

/// decodeUTF16 decodes UTF-16 code units, failing on unpaired surrogates.
pub(crate) fn decode_utf16(units: impl Iterator<Item = u16>) -> Option<String> {
    char::decode_utf16(units)
        .collect::<std::result::Result<String, _>>()
        .ok()
}

/// declaredEncoding returns the encoding an XML declaration at the very
/// start of text names.
pub(crate) fn declared_encoding(text: &str) -> Option<&str> {
    let rest = text.strip_prefix("<?xml")?;
    let (d, _) = rest.split_once("?>")?;
    let (_, v) = d.split_once("encoding")?;
    let v = strings::trim_left_func(v, gostd::unicode::is_space).strip_prefix('=')?;
    let v = strings::trim_left_func(v, gostd::unicode::is_space);
    let q = v.chars().next().filter(|&q| q == '"' || q == '\'')?;
    v[1..].split_once(q).map(|(name, _)| name)
}

/// charNotAllowed returns the disallowed-character message for rune r.
pub(crate) fn char_not_allowed(r: char) -> String {
    format!("character U+{:04X} is not allowed in XML", r as u32)
}

/// parsePart parses a part's bytes, which the view keeps (its names, values
/// and texts are substrings of them), into a resolved document, or returns
/// the error category docxdriver reports for it (without the "xml: "
/// prefix). The document is None exactly when the category is not empty.
pub(crate) fn parse_part(b: &'static [u8]) -> (Option<Rc<Document>>, String) {
    let src = match part_text(b) {
        Ok(src) => src,
        Err(msg) => return (None, msg),
    };
    // The view is built as the part is read, without its tree. A part
    // the scan refuses, or whose view it cannot resolve, is parsed again
    // through its tree to name the fault as docxdriver does.
    let mut v = new_viewer();
    if ooxml_tree::scan_string(src, &mut v).is_ok() && v.msg.is_empty() && v.doc.root().is_some() {
        return (Some(v.finish(b, src)), String::new());
    }
    drop(v);
    parse_tree(b, src)
}

/// parsePartTree is parsePart through the part's tree, without the scan.
#[cfg(test)]
pub(crate) fn parse_part_tree(b: &'static [u8]) -> (Option<Rc<Document>>, String) {
    match part_text(b) {
        Ok(src) => parse_tree(b, src),
        Err(msg) => (None, msg),
    }
}

/// leaked keeps text for the life of the process: borrowed text as it is.
fn leaked(text: Cow<'static, str>) -> &'static str {
    match text {
        Cow::Borrowed(s) => s,
        Cow::Owned(s) => Box::leak(s.into_boxed_str()),
    }
}

/// partText decodes a part's bytes to the UTF-8 text the tokenizer reads,
/// or returns the error category of an encoding or character fault.
pub(crate) fn part_text(b: &'static [u8]) -> std::result::Result<&'static str, String> {
    let text = decode_xml(b)?;
    if let Some(r) = bad_char(&text) {
        return Err(char_not_allowed(r));
    }
    let text = match text {
        Cow::Borrowed(s) => declare_utf8(s.strip_prefix('\u{feff}').unwrap_or(s)),
        Cow::Owned(s) => {
            Cow::Owned(declare_utf8(s.strip_prefix('\u{feff}').unwrap_or(&s)).into_owned())
        }
    };
    Ok(leaked(text))
}

/// bad_char is the first character of text XML does not allow. Only bytes
/// that are not printable ASCII are looked at as characters.
fn bad_char(text: &str) -> Option<char> {
    let plain = |c: &u8| (b' '..0x80).contains(c);
    let mut at = 0;
    while at < text.len() {
        let rest = &text.as_bytes()[at..];
        if let Some(block) = rest.first_chunk::<32>()
            && block.iter().fold(true, |all, c| all & plain(c))
        {
            at += 32;
            continue;
        }
        // The block's end can be inside a character: go on after it.
        let end = (at + 32).min(text.len());
        for r in text[at..].chars() {
            if !(' '..'\u{80}').contains(&r) && !ooxml_xmlscan::is_xml_char(r) && r != '\u{feff}' {
                return Some(r);
            }
            at += r.len_utf8();
            if at >= end {
                break;
            }
        }
    }
    None
}

/// parseTree parses src, a part's text (b its bytes), through its tree,
/// rewriting the faults docxdriver's parser accepted.
///
/// A tree is built of the first and the last text alone: the rounds between
/// only check, on a text of their own, so they keep nothing.
pub(crate) fn parse_tree(b: &[u8], src: &'static str) -> (Option<Rc<Document>>, String) {
    let built = |d, src| match build(d) {
        Ok(v) => (Some(v.finish(b, src)), String::new()),
        Err(msg) => (None, msg),
    };
    let mut fault = match ooxml_tree::parse_string(src) {
        Ok(d) => return built(d, src),
        Err(err) => err,
    };
    let mut text = Cow::Borrowed(src);
    for _ in 0..MAX_FIXUPS {
        text = match classify(&text, &fault) {
            Ok(fixed) => Cow::Owned(fixed),
            Err(msg) => return (None, msg),
        };
        fault = match ooxml_tree::check_tokens(&text) {
            Err(err) => err,
            Ok(()) => {
                let src = leaked(text);
                return match ooxml_tree::parse_string(src) {
                    Ok(d) => built(d, src),
                    // A namespace fault, which no rewriting mends.
                    Err(err) => (None, classify(src, &err).err().unwrap_or_default()),
                };
            }
        };
    }
    match classify(&text, &fault) {
        Ok(_) => (None, "not well-formed: syntax error".to_string()),
        Err(msg) => (None, msg),
    }
}

/// declareUTF8 rewrites the encoding an XML declaration at the start
/// names to UTF-8: decodeXML has checked it against the bytes and turned
/// UTF-16 into UTF-8, and the tokenizer reads UTF-8 only. Text that needs
/// no change is returned as it is.
pub(crate) fn declare_utf8(src: &str) -> Cow<'_, str> {
    let Some((start, end)) = encoding_span(src) else {
        return Cow::Borrowed(src);
    };
    if &src[start..end] == "UTF-8" {
        return Cow::Borrowed(src);
    }
    Cow::Owned([&src[..start], "UTF-8", &src[end..]].concat())
}

/// encoding_span returns the span of the encoding name in the XML
/// declaration src starts with.
fn encoding_span(src: &str) -> Option<(usize, usize)> {
    if !src.starts_with("<?xml") {
        return None;
    }
    let end = src.find("?>")?;
    let b = &src.as_bytes()[..end];
    let skip = |mut j: usize| {
        while b.get(j).is_some_and(|&c| is_space_byte(c)) {
            j += 1;
        }
        j
    };
    let j = skip(src[..end].find("encoding")? + "encoding".len());
    if b.get(j) != Some(&b'=') {
        return None;
    }
    let j = skip(j + 1);
    let q = *b.get(j).filter(|&&q| q == b'"' || q == b'\'')?;
    let k = b[j + 1..].iter().position(|&c| c == q)?;
    Some((j + 1, j + 1 + k))
}

/// build resolves a parsed part. It applies the one check docxdriver's
/// parser made that the tokenizer does not: no DTD.
pub(crate) fn build(d: ooxml_tree::Document) -> std::result::Result<Viewer, String> {
    let mut v = new_viewer();
    for c in d.node().children_seq() {
        match c.kind() {
            Kind::DoctypeNode => return Err("contains a DTD".to_string()),
            Kind::ElementNode if v.build_element(c).is_err() => {
                return Err(v.msg);
            }
            _ => {}
        }
    }
    if v.doc.root().is_none() {
        return Err("not well-formed: no root element".to_string());
    }
    Ok(v)
}

gostd::sentinel! {
    /// errView stops a scan whose part the view cannot resolve; the message
    /// is in viewer.msg.
    pub(crate) fn err_view = "integrity: view refused"
}

/// Recent is what the raw name resolved to in a namespace scope: as an
/// attribute, a name without a prefix has no namespace.
#[derive(Clone)]
struct Recent {
    name: &'static str,
    scope: u32,
    attribute: bool,
    qn: Rc<Qn>,
}

/// RECENT is the number of recent names a view keeps, a power of two.
const RECENT: usize = 256;

/// recent_slot is where a name is kept among the recent ones; names that
/// share a slot displace each other.
fn recent_slot(name: &str, attribute: bool) -> usize {
    let b = name.as_bytes();
    let at = |i: usize| b.get(i).copied().map_or(0, usize::from);
    let n = b.len();
    let sum = at(n.wrapping_sub(1)) * 31
        + at(n / 2) * 17
        + at(n.saturating_sub(3)) * 5
        + at(2) * 3
        + n * 7
        + usize::from(attribute);
    sum % RECENT
}

/// viewer builds a document's view from its nodes in document order, from
/// a tree (build) or as the part is read (tree.Scan). Names are interned.
pub(crate) struct Viewer {
    pub(crate) doc: Rc<Document>,
    pub(crate) starts: Vec<i64>,
    /// stack holds the open elements, each with its last element child.
    pub(crate) stack: Vec<(Rc<Element>, Option<Rc<Element>>)>,
    /// names are the interned names, by namespace, then local and prefix.
    pub(crate) names: HashMap<String, HashMap<(&'static str, &'static str), Rc<Qn>>>,
    /// interned is the number of names.
    interned: u32,
    /// scopes number the namespace scopes of the open elements: an element
    /// with declarations opens one of its own.
    scopes: Vec<u32>,
    last_scope: u32,
    /// recent are names as they were last resolved (see recent_slot).
    recent: Vec<Option<Recent>>,
    pub(crate) msg: String,
}

impl ooxml_tree::Visitor for Viewer {
    fn end(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        Viewer::end(self, n)
    }
    fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        Viewer::leaf(self, n)
    }
    fn start(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        Viewer::start(self, n)
    }
}

/// newViewer returns an empty XML viewer.
pub(crate) fn new_viewer() -> Viewer {
    Viewer {
        doc: Rc::default(),
        starts: Vec::new(),
        stack: Vec::new(),
        names: HashMap::new(),
        interned: 0,
        scopes: Vec::new(),
        last_scope: 0,
        recent: vec![None; RECENT],
        msg: String::new(),
    }
}

/// cut_name splits a qualified name into its prefix ("" for none) and local
/// part.
fn cut_name(name: &'static str) -> (&'static str, &'static str) {
    match name.split_once(':') {
        Some((prefix, local)) if !local.is_empty() => (prefix, local),
        Some((local, _)) => ("", local),
        None => ("", name),
    }
}

impl Viewer {
    /// finish returns the document built from parsed, the text of the part
    /// raw.
    fn finish(self, raw: &[u8], parsed: &str) -> Rc<Document> {
        let starts = starts_in(self.starts, raw, parsed).map(Rc::new);
        *self.doc.starts.borrow_mut() = starts;
        self.doc
    }

    /// buildElement resolves n and its subtree, whose depth the tokenizer
    /// bounds at tree.MaxDepth. On an error the message is in msg.
    pub(crate) fn build_element(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        self.start(n)?;
        for c in n.children_seq() {
            if c.kind() == Kind::ElementNode {
                self.build_element(c)?;
            } else {
                self.leaf(c)?;
            }
        }
        self.end(n)
    }

    /// intern returns the canonical qualified name for ns, local and prefix.
    pub(crate) fn intern(&mut self, ns: &str, local: &'static str, prefix: &'static str) -> Rc<Qn> {
        if let Some(q) = self.names.get(ns).and_then(|m| m.get(&(local, prefix))) {
            return q.clone();
        }
        let q = Rc::new(Qn {
            id: self.interned,
            w: ns == W_NS,
            ns: ns.to_string(),
            local: local.to_string(),
            prefix: prefix.to_string(),
        });
        self.interned += 1;
        self.names
            .entry(ns.to_string())
            .or_default()
            .insert((local, prefix), q.clone());
        q
    }

    /// recent is what name last resolved to, if that was in the innermost
    /// scope.
    fn recent(&self, name: &str, attribute: bool) -> Option<Rc<Qn>> {
        let r = self.recent[recent_slot(name, attribute)].as_ref()?;
        let same =
            r.attribute == attribute && Some(&r.scope) == self.scopes.last() && same(r.name, name);
        same.then(|| r.qn.clone())
    }

    /// remember keeps what name resolved to in the innermost scope.
    fn remember(&mut self, name: &'static str, attribute: bool, qn: &Rc<Qn>) {
        if let Some(&scope) = self.scopes.last() {
            self.recent[recent_slot(name, attribute)] = Some(Recent {
                name,
                scope,
                attribute,
                qn: qn.clone(),
            });
        }
    }

    /// fail records msg and returns the viewer error.
    pub(crate) fn fail(&mut self, msg: impl Into<String>) -> gostd::Error {
        self.msg = msg.into();
        err_view()
    }

    /// Start opens element n.
    pub fn start(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        let d = self.doc.clone();
        let parent = self.stack.last().map(|(e, _)| e.clone());
        if parent.is_none() && d.size() > 0 {
            return Err(self.fail("not well-formed: more than one root element"));
        }
        self.starts.push(n.span().map_or(0, |(start, _)| start));
        // The strings the view keeps (values, texts, names) are those the
        // tokenizer gives: substrings of its text of the part where they
        // need no decoding, which the view holds instead of copying each.
        let mut decls = Vec::new();
        let mut named = Vec::new();
        for (name, value) in n.attrs_seq() {
            if name == "xmlns" {
                decls.push(Decl {
                    prefix: "",
                    uri: Rc::from(&*value),
                });
            } else if let Some(prefix) = name.strip_prefix("xmlns:") {
                decls.push(Decl {
                    prefix,
                    uri: Rc::from(&*value),
                });
            } else {
                named.push((name, value));
            }
        }
        if !decls.is_empty() || self.scopes.is_empty() {
            self.last_scope += 1;
            self.scopes.push(self.last_scope);
        } else if let Some(&scope) = self.scopes.last() {
            self.scopes.push(scope);
        }
        let resolve = |prefix: &str| resolve_prefix(&decls, || parent.clone(), prefix);
        let qn = match self.recent(n.name(), false) {
            Some(qn) => qn,
            None => {
                let (prefix, local) = cut_name(n.name());
                let qn = self.intern(resolve(prefix).as_deref().unwrap_or(""), local, prefix);
                self.remember(n.name(), false, &qn);
                qn
            }
        };
        let mut attributes = Vec::with_capacity(named.len());
        for (name, value) in named {
            let qn = match self.recent(name, true) {
                Some(qn) => qn,
                None => {
                    let (prefix, local) = cut_name(name);
                    let qn = if prefix.is_empty() {
                        self.intern("", local, prefix)
                    } else {
                        match resolve(prefix) {
                            Some(uri) => self.intern(&uri, local, prefix),
                            None => {
                                return Err(
                                    self.fail(format!("undeclared namespace prefix {prefix}"))
                                );
                            }
                        }
                    };
                    self.remember(name, true, &qn);
                    qn
                }
            };
            attributes.push(Attribute { qn, value });
        }
        let e = Rc::new(Element {
            qn,
            doc: d.clone(),
            index: d.size() as i32,
            end: Cell::new(0),
            parent: parent.as_ref().map_or(NONE, |p| p.index),
            first: Cell::new(NONE),
            next: Cell::new(NONE),
            attributes,
            t0: d.texts.borrow().len() as i32,
            t1: Cell::new(0),
            decls,
        });
        d.els.borrow_mut().push(e.clone());
        if let Some((p, last)) = self.stack.last_mut() {
            match last {
                None => p.first.set(e.index),
                Some(last) => last.next.set(e.index),
            }
            *last = Some(e.clone());
        }
        self.stack.push((e, None));
        Ok(())
    }

    /// End closes the open element.
    pub fn end(&mut self, _: Node) -> std::result::Result<(), gostd::Error> {
        self.scopes.pop();
        if let Some((e, _)) = self.stack.pop() {
            e.end.set(self.doc.size() as i32);
            e.t1.set(self.doc.texts.borrow().len() as i32);
        }
        Ok(())
    }

    /// Leaf adds character data to the open element; a DTD refuses the part.
    pub fn leaf(&mut self, n: Node) -> std::result::Result<(), gostd::Error> {
        if n.kind() == Kind::DoctypeNode {
            return Err(self.fail("contains a DTD"));
        }
        let Some((e, _)) = self.stack.last() else {
            return Ok(());
        };
        let s = match n.kind() {
            Kind::TextNode => decode_text(n.raw_string()),
            Kind::CDataNode => {
                let r = n.raw_string();
                normalize_eol(r.get(9..r.len().saturating_sub(3)).unwrap_or(""))
            }
            _ => return Ok(()),
        };
        self.doc
            .texts
            .borrow_mut()
            .push(TextRun { s, owner: e.index });
        Ok(())
    }
}

/// startsIn returns the element offsets found in parsed, the text the
/// tokenizer read, as offsets in raw, the part's bytes: the same when the
/// two are equal, shifted past a byte order mark it lacks, and None when
/// parsing rewrote the part.
pub(crate) fn starts_in(mut starts: Vec<i64>, raw: &[u8], parsed: &str) -> Option<Vec<i64>> {
    if strings::bytes::same(raw, parsed.as_bytes()) {
        return Some(starts);
    }
    if raw.strip_prefix("\u{feff}".as_bytes()) == Some(parsed.as_bytes()) {
        for s in &mut starts {
            *s += 3;
        }
        return Some(starts);
    }
    None
}

/// normalizeEOL converts CRLF and CR line ends in s to LF.
pub(crate) fn normalize_eol(s: &str) -> Cow<'_, str> {
    if !s.contains('\r') {
        return Cow::Borrowed(s);
    }
    Cow::Owned(s.replace("\r\n", "\n").replace('\r', "\n"))
}

/// decodeText decodes the references in well-formed character data and
/// normalises its line ends. Text with neither is returned as it is.
pub(crate) fn decode_text(raw: &str) -> Cow<'_, str> {
    if !raw.contains(['&', '\r']) {
        return Cow::Borrowed(raw);
    }
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find(['&', '\r']) {
        out.push_str(&rest[..i]);
        let tail = &rest[i + 1..];
        if rest.as_bytes()[i] == b'\r' {
            out.push('\n');
            rest = tail.strip_prefix('\n').unwrap_or(tail);
            continue;
        }
        match tail
            .split_once(';')
            .and_then(|(body, after)| Some((resolve_ref(body)?, after)))
        {
            Some((r, after)) => {
                out.push(r);
                rest = after;
            }
            None => {
                out.push('&');
                rest = tail;
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

/// resolveRef resolves the body of a reference (between & and ;).
pub(crate) fn resolve_ref(body: &str) -> Option<char> {
    match body {
        "amp" => Some('&'),
        "lt" => Some('<'),
        "gt" => Some('>'),
        "quot" => Some('"'),
        "apos" => Some('\''),
        _ => char_ref(body),
    }
}

/// charRef parses a character reference body ("#65", "#x41") as Rust's
/// quick-xml does: the value must be a Unicode scalar value other than 0.
pub(crate) fn char_ref(body: &str) -> Option<char> {
    let digits = body.strip_prefix('#')?;
    let (digits, base) = match digits.strip_prefix('x') {
        Some(h) => (h, 16),
        None => (digits, 10),
    };
    if digits.starts_with('+') {
        return None;
    }
    let v = parse_rust_uint(digits, base, 0x10FFFF)?;
    if v == 0 {
        None
    } else {
        char::from_u32(v as u32)
    }
}

/// parseRustUint parses digits as Rust's from_str_radix does for an
/// unsigned type (an optional leading +), failing above limit.
pub(crate) fn parse_rust_uint(s: &str, base: u64, limit: u64) -> Option<u64> {
    let s = s.strip_prefix('+').unwrap_or(s);
    if s.is_empty() {
        return None;
    }
    let mut v = 0u64;
    for c in s.bytes() {
        let d = digit_value(c).filter(|&d| d < base)?;
        v = v.wrapping_mul(base).wrapping_add(d);
        if v > limit {
            return None;
        }
    }
    Some(v)
}

/// digitValue returns the value of c as a hexadecimal digit, or false.
pub(crate) fn digit_value(c: u8) -> Option<u64> {
    match c {
        b'0'..=b'9' => Some(u64::from(c - b'0')),
        b'a'..=b'z' => Some(u64::from(c - b'a') + 10),
        b'A'..=b'Z' => Some(u64::from(c - b'A') + 10),
        _ => None,
    }
}

/// isNCName reports whether s is an XML NCName (Namespaces in XML). docxdriver
/// tested Rust's alphabetic and alphanumeric classes instead, which refuse
/// valid names with combining marks and admit some invalid ones.
pub(crate) fn is_nc_name(s: &str) -> bool {
    let mut chars = s.chars();
    chars
        .next()
        .is_some_and(|r| r != ':' && ooxml_xmlscan::is_name_start(r))
        && chars.all(|r| r != ':' && ooxml_xmlscan::is_name_char(r))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// mustParse parses s, which is well formed.
    fn must_parse(s: &'static str) -> Rc<Document> {
        let (d, msg) = parse_part(s.as_bytes());
        assert_eq!(msg, "", "{s}");
        d.unwrap()
    }

    // Ported from the tests of docxdriver 0.5.2's integrity/tree.rs.
    #[test]
    fn rejects_what_word_rejects() {
        for (input, want) in [
            ("<a/>", ""),
            ("<!DOCTYPE a><a/>", "DTD"),
            ("<a>&#1;</a>", "U+0001"),
            ("<a>\x01</a>", "U+0001"),
            ("<p:a/>", "undeclared"),
            ("<a b='1' b='2'/>", "not well-formed"),
            (
                "<a xmlns:x='u' xmlns:y='u' x:b='1' y:b='2'/>",
                "not well-formed",
            ),
            ("<a><b></a>", "not well-formed"),
            ("<a/><b/>", "not well-formed"),
            ("<a>&nbsp;</a>", "not well-formed"),
            (
                "<?xml version='1.0' encoding='windows-1252'?><a/>",
                "windows-1252",
            ),
        ] {
            let (_, got) = parse_part(input.as_bytes());
            assert!(
                got.is_empty() == want.is_empty() && got.contains(want),
                "{input:?}: {got:?}, want {want:?}"
            );
        }
    }

    #[test]
    fn encodings() {
        let mut utf16 = vec![0xFF, 0xFE];
        for u in "<?xml version='1.0' encoding='UTF-8'?><a/>".encode_utf16() {
            utf16.extend(u.to_le_bytes());
        }
        assert_eq!(
            decode_xml(&utf16).unwrap_err(),
            "declares encoding utf-8 but is utf-16"
        );
        assert_eq!(decode_xml(&[0xFE, 0xFF, 0, b'a']).unwrap(), "a");
        assert_eq!(
            decode_xml(&[0xFE, 0xFF, 0xD8, 0]).unwrap_err(),
            "invalid UTF-16"
        );
        assert_eq!(decode_xml(&[0xFE, 0xFF, 0]).unwrap_err(), "invalid UTF-16");
        assert_eq!(
            decode_xml(b"<\0").unwrap_err(),
            "UTF-16 without a byte order mark"
        );
        assert_eq!(
            decode_xml(b"\xEF\xBB\xBF\xFF").unwrap_err(),
            "invalid UTF-8"
        );
        assert_eq!(decode_xml(b"").unwrap(), "");
        assert_eq!(
            declare_utf8("<?xml version='1.0' encoding = 'utf-16le'?><a/>"),
            "<?xml version='1.0' encoding = 'UTF-8'?><a/>"
        );
        assert_eq!(declare_utf8("<?xml encoding=é?>"), "<?xml encoding=é?>");
        assert_eq!(
            starts_in(vec![0, 4], "\u{feff}<a/>".as_bytes(), "<a/>"),
            Some(vec![3, 7])
        );
        assert_eq!(starts_in(vec![0], b"<b/>", "<a/>"), None);
    }

    #[test]
    fn references() {
        assert_eq!(
            decode_text("1&lt;\r\n2\r&#x41;&bogus;&#13;é&"),
            "1<\n2\nA&bogus;\ré&"
        );
        assert_eq!(normalize_eol("a\r\nb\rc"), "a\nb\nc");
        assert_eq!(char_ref("#x10FFFF"), Some('\u{10FFFF}'));
        for body in ["#0", "#xD800", "#x110000", "#+65", "#", "#x", "65", "#6a"] {
            assert_eq!(char_ref(body), None, "{body}");
        }
        assert_eq!(parse_rust_uint("+f", 16, 0xFF), Some(15));
        assert_eq!(parse_rust_uint("100", 16, 0xFF), None);
    }

    // What the resolved view holds: references decoded, line ends normalised
    // in text and attribute values, CDATA merged into text.
    #[test]
    fn decoded_content() {
        let d = must_parse("<a b='x\r\ny&#10;z'>1&lt;\r\n2<![CDATA[<3\r]]>&#13;</a>");
        let root = d.root().unwrap();
        assert_eq!(root.attr_or("", "b"), "x y\nz");
        assert_eq!(root.text(), "1<\n2<3\n\r");
        assert!(root.has_text());
    }

    /// dump writes a view in document order: names, attributes,
    /// declarations, text runs and element offsets.
    fn dump(d: &Document) -> String {
        let starts = d.element_starts();
        let mut out = String::new();
        for e in d.elements() {
            let own = (e.index, e.parent, e.first.get(), e.next.get(), e.end.get());
            let start = starts.as_ref().map(|s| s[e.index as usize]);
            out += &format!(
                "{own:?} {:?} {:?} {:?} {:?} {} {start:?}\n",
                e.qn,
                e.attributes,
                e.decls,
                e.text(),
                e.has_text()
            );
        }
        out
    }

    // The view built as a part is read (tree.Scan) is the one built from
    // its parsed tree.
    #[test]
    fn scan_view_matches_tree() {
        for s in [
            "<a b='x\r\ny&#10;z'>1&lt;\r\n2<![CDATA[<3\r]]>&#13;</a>",
            r#"<?xml version="1.0"?><!--c--><w:document xmlns:w="urn:w" xmlns="urn:d"><w:body><w:p w:x="1"> a <!--k--> b <w:r><?pi x?><w:t xml:space="preserve"> t </w:t></w:r> tail</w:p><x xmlns=""/><y/></w:body></w:document><!--after-->"#,
            r#"<r xmlns:a="urn:a"><a:x a:y="1" z="2"><b xmlns:a="urn:b" a:q="3"/></a:x></r>"#,
        ] {
            let (want, msg) = parse_part_tree(s.as_bytes());
            assert_eq!(msg, "", "{s}");
            assert_eq!(dump(&must_parse(s)), dump(&want.unwrap()), "{s}");
        }
    }

    // A colon names a QName, never an NCName.
    #[test]
    fn nc_name_refuses_a_colon() {
        for s in ["a", "_a-1.0", "éx"] {
            assert!(is_nc_name(s), "{s}");
        }
        for s in ["", ":", ":a", "a:", "a:b", "a:b:c"] {
            assert!(!is_nc_name(s), "{s}");
        }
    }

    #[test]
    fn long_references_are_rewritten_up_to_the_limit() {
        let part = |n: usize, rest: &str| {
            let refs = format!("&#{}65;", "0".repeat(70)).repeat(n);
            let src: &'static str = Box::leak(format!("<a>{refs}{rest}</a>").into_boxed_str());
            let (doc, fault) = parse_tree(src.as_bytes(), src);
            (doc.is_some(), fault)
        };
        let limit = MAX_FIXUPS as usize;
        assert_eq!(part(limit, ""), (true, String::new()));
        assert_eq!(part(limit + 1, "").1, "not well-formed: syntax error");
        assert_eq!(part(2, "<z:b/>").1, "undeclared namespace prefix z");
        assert_eq!(part(2, "<z:b/>&c;").1, "not well-formed: undefined entity");
    }
}
