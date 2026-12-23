use crate::*;
use gostd::Result;
use ooxml_xmlscan::{decode_attr, decode_text, is_space};
use std::borrow::Cow;

/// ScanNode is a node [`scan_borrowed`] reports. Its names, values and text
/// are substrings of the scanned source where they need no decoding, so it
/// holds nothing of its own and is valid as long as the source is.
#[derive(Copy, Clone, Debug)]
pub struct ScanNode<'a> {
    pub(crate) src: &'a str,
    pub(crate) kind: Kind,
    /// An element's qualified name.
    pub(crate) qname: &'a str,
    pub(crate) start: usize,
    pub(crate) end: usize,
    /// The end of an element's start tag.
    pub(crate) tag_end: usize,
    /// The element declares namespaces.
    pub(crate) decls: bool,
}

/// ScanVisitor receives the nodes [`scan_borrowed`] reads, in document
/// order. An error stops the scan and is returned.
pub trait ScanVisitor<'a> {
    /// start is called for an element once its start tag is read; the
    /// node's span is the start tag's.
    fn start(&mut self, n: ScanNode<'a>) -> Result<()>;
    /// end is called when its end tag is read (right after start for a
    /// self-closing one); the node's span is the element's.
    fn end(&mut self, n: ScanNode<'a>) -> Result<()>;
    /// leaf is called for every other node: text, CDATA, comment,
    /// processing instruction and doctype, the prolog's included.
    fn leaf(&mut self, n: ScanNode<'a>) -> Result<()>;
}

/// The attributes of a start tag, in document order, as written: names and
/// undecoded values.
struct RawAttrs<'a> {
    /// What follows the last attribute read.
    rest: &'a str,
}

impl<'a> Iterator for RawAttrs<'a> {
    type Item = (&'a str, &'a str);

    fn next(&mut self) -> Option<(&'a str, &'a str)> {
        // The tag was checked when it was read, so it is well formed.
        let at = self.rest.bytes().position(|c| !is_space(c))?;
        let rest = &self.rest[at..];
        let b = rest.as_bytes();
        if matches!(b[0], b'/' | b'>') {
            return None;
        }
        let name = b.iter().position(|&c| c == b'=' || is_space(c))?;
        let open = name + b[name..].iter().position(|&c| c == b'"' || c == b'\'')?;
        let value = &rest[open + 1..];
        let len = value.bytes().position(|c| c == b[open])?;
        self.rest = &value[len + 1..];
        Some((&rest[..name], &value[..len]))
    }
}

impl<'a> ScanNode<'a> {
    /// kind reports the node's kind.
    pub fn kind(self) -> Kind {
        self.kind
    }

    /// name returns an element's qualified name as written, or a processing
    /// instruction's target.
    pub fn name(self) -> &'a str {
        if self.kind == Kind::PINode {
            pi_target(self.raw())
        } else {
            self.qname
        }
    }

    /// prefix returns the prefix of an element's name, or "" if unprefixed.
    pub fn prefix(self) -> &'a str {
        split_q_name(self.qname).0
    }

    /// local returns the local part of an element's name.
    pub fn local(self) -> &'a str {
        split_q_name(self.qname).1
    }

    /// raw returns the node's text as written.
    pub fn raw(self) -> &'a str {
        &self.src[self.start..self.end]
    }

    /// span returns the node's byte span in the source.
    pub fn span(self) -> (i64, i64) {
        (self.start as i64, self.end as i64)
    }

    /// data returns the decoded character data of a text or CDATA node, ""
    /// for any other.
    pub fn data(self) -> Cow<'a, str> {
        let raw = self.raw();
        match self.kind {
            Kind::TextNode => decode_text(raw),
            Kind::CDataNode => Cow::Borrowed(&raw["<![CDATA[".len()..raw.len() - "]]>".len()]),
            _ => Cow::Borrowed(""),
        }
    }

    /// end_tag returns an element's end tag as written, "" when it is
    /// self-closing. It is known in end, and "" before.
    pub fn end_tag(self) -> &'a str {
        if self.kind != Kind::ElementNode || self.end == self.tag_end {
            return "";
        }
        // The text of the element holds no "<" after its end tag's.
        let raw = self.raw();
        &raw[raw.rfind('<').unwrap_or(raw.len())..]
    }

    /// raw_attrs iterates over an element's attributes as written.
    fn raw_attrs(self) -> RawAttrs<'a> {
        let from = self.start + 1 + self.qname.len();
        RawAttrs {
            rest: if self.kind == Kind::ElementNode {
                &self.src[from..self.tag_end]
            } else {
                ""
            },
        }
    }

    /// has_attrs reports whether an element has an attribute, namespace
    /// declarations included.
    pub fn has_attrs(self) -> bool {
        self.raw_attrs().next().is_some()
    }

    /// attr returns the decoded value of the attribute with qualified name
    /// qname as written (for example "r:id").
    pub fn attr(self, qname: &str) -> Option<Cow<'a, str>> {
        self.raw_attrs()
            .find(|a| a.0 == qname)
            .map(|a| decode_attr(a.1))
    }

    /// attrs_seq yields an element's attributes in document order, namespace
    /// declarations included: each qualified name as written and its decoded
    /// value.
    pub fn attrs_seq(self) -> impl Iterator<Item = (&'a str, Cow<'a, str>)> {
        self.raw_attrs().map(|(name, raw)| (name, decode_attr(raw)))
    }

    /// attr_names_seq yields the qualified names of an element's attributes
    /// in document order, namespace declarations included.
    pub fn attr_names_seq(self) -> impl Iterator<Item = &'a str> {
        self.raw_attrs().map(|a| a.0)
    }

    /// declares reports whether an element makes a namespace declaration.
    pub fn declares(self) -> bool {
        self.decls
    }

    /// declarations yields the namespace declarations an element makes, in
    /// document order: the prefix ("" for the default namespace) and the URI.
    pub fn declarations(self) -> impl Iterator<Item = (&'a str, Cow<'a, str>)> {
        let attrs = self.decls.then(|| self.raw_attrs()).into_iter().flatten();
        attrs.filter_map(|(name, raw)| Some((decl_of(name)?, decode_attr(raw))))
    }
}

/// ScanStack is [`NSStack`] for a [`ScanVisitor`]: push in start, pop in
/// end, once per element.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ScanStack<'a> {
    /// every declaration in scope, outermost first
    binds: Vec<(&'a str, Cow<'a, str>)>,
    /// how many binds there were before each open element
    marks: Vec<usize>,
}

impl<'a> ScanStack<'a> {
    /// push records the namespace declarations of element n for n and its
    /// descendants.
    pub fn push(&mut self, n: ScanNode<'a>) {
        self.marks.push(self.binds.len());
        if n.decls {
            self.binds.extend(n.declarations());
        }
    }

    /// pop drops the declarations of the innermost element pushed.
    pub fn pop(&mut self) {
        if let Some(outer) = self.marks.pop() {
            self.binds.truncate(outer);
        }
    }

    /// lookup returns the namespace URI bound to prefix ("" for the default
    /// namespace; "xml" is always bound) in the innermost scope pushed, and
    /// None when none is.
    pub fn lookup(&self, prefix: &str) -> Option<&str> {
        match prefix {
            "xml" => return Some(XML_NAMESPACE),
            "xmlns" => return Some(XMLNS_NAMESPACE),
            _ => {}
        }
        let (_, uri) = self.binds.iter().rev().find(|d| d.0 == prefix)?;
        (!prefix.is_empty() || !uri.is_empty()).then_some(uri)
    }

    /// space returns the namespace URI of element n's name in the scope
    /// pushed so far (n itself pushed): "" for no namespace or an undeclared
    /// prefix.
    pub fn space(&self, n: ScanNode<'_>) -> &str {
        self.lookup(n.prefix()).unwrap_or_default()
    }

    /// attr_ns returns the decoded value of element n's attribute whose
    /// namespace is uri and local name is local, resolving its prefix in the
    /// scope pushed so far ("" uri for an unprefixed attribute).
    pub fn attr_ns<'n>(&self, n: ScanNode<'n>, uri: &str, local: &str) -> Option<Cow<'n, str>> {
        let (_, raw) = n.raw_attrs().find(|&(name, _)| {
            let (p, l) = split_q_name(name);
            decl_of(name).is_none()
                && l == local
                && if p.is_empty() {
                    uri.is_empty()
                } else {
                    self.lookup(p) == Some(uri)
                }
        })?;
        Some(decode_attr(raw))
    }
}
