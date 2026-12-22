use crate::*;
use std::borrow::Cow;

impl Document {
    /// Bytes serialises the document. An unmodified document is returned as the
    /// exact bytes it was parsed from.
    pub fn bytes(self) -> Vec<u8> {
        let src = self.0.source();
        if !self.0.has(F_DIRTY) {
            return src.as_bytes().to_vec();
        }
        let mut buf = String::with_capacity(src.len() + src.len() / 16);
        self.0.write_to(&mut buf);
        buf.into_bytes()
    }
}

impl Node {
    /// Bytes serialises the subtree rooted at n. Unmodified nodes are copied
    /// from their original bytes.
    pub fn bytes(self) -> Vec<u8> {
        let mut buf = String::new();
        self.write_to(&mut buf);
        buf.into_bytes()
    }

    /// writeTo writes node n's serialisation to buf. It walks the links, so a
    /// tree of any depth is written without recursion.
    pub(crate) fn write_to(self, buf: &mut String) {
        let mut n = self;
        loop {
            if n.write_open(buf) {
                if let Some(c) = n.0.first.get() {
                    n = c;
                    continue;
                }
                n.write_close(buf);
            }
            loop {
                if n == self {
                    return;
                }
                if let Some(next) = n.0.next.get() {
                    n = next;
                    break;
                }
                let Some(parent) = n.0.parent.get() else {
                    return;
                };
                n = parent;
                n.write_close(buf);
            }
        }
    }

    /// write_open writes what comes before node n's children, or all of n
    /// when its span or raw text is, and reports whether its children and
    /// [`Node::write_close`] follow.
    pub(crate) fn write_open(self, buf: &mut String) -> bool {
        let parsed = self.0.src.get().is_some();
        match self.0.kind.get() {
            Kind::DocumentNode | Kind::ElementNode if parsed && !self.has(F_DIRTY) => {
                buf.push_str(self.span_());
                false
            }
            Kind::DocumentNode => true,
            Kind::ElementNode => {
                let empty = self.written_empty();
                match self.kept_start_tag(empty) {
                    Some(tag) => buf.push_str(tag),
                    None => self.write_start_tag(buf, empty),
                }
                !empty
            }
            _ => {
                buf.push_str(self.raw_str());
                false
            }
        }
    }

    /// write_close writes what comes after node n's children.
    pub(crate) fn write_close(self, buf: &mut String) {
        if self.0.kind.get() != Kind::ElementNode {
            return;
        }
        let et = self.end_tag_();
        if !et.is_empty() {
            buf.push_str(et);
            return;
        }
        buf.push_str("</");
        buf.push_str(self.qname());
        buf.push('>');
    }

    /// written_empty reports whether element n is written in the empty form.
    fn written_empty(self) -> bool {
        self.has(F_SELF_CLOSE) && self.0.first.get().is_none()
    }

    /// kept_start_tag returns the start tag as parsed when it is still what
    /// is written, given whether the empty form is.
    fn kept_start_tag(self, empty: bool) -> Option<&'static str> {
        let kept =
            !self.has(F_TAG_DIRTY) && self.0.src.get().is_some() && empty == self.has(F_SELF_CLOSE);
        kept.then(|| self.start_tag_text())
    }

    /// StartTag returns an element's start tag exactly as it will be written:
    /// "<p:sp>", or the whole "<a:off .../>" for an element written in the
    /// empty form. It returns nothing for other kinds of node.
    pub fn start_tag(self) -> Cow<'static, [u8]> {
        if self.0.kind.get() != Kind::ElementNode {
            return Cow::Borrowed(&[]);
        }
        let empty = self.written_empty();
        if let Some(tag) = self.kept_start_tag(empty) {
            return Cow::Borrowed(tag.as_bytes());
        }
        let mut buf = String::new();
        self.write_start_tag(&mut buf, empty);
        Cow::Owned(buf.into_bytes())
    }

    /// EndTag returns an element's end tag exactly as it will be written, or
    /// nothing when the element is written in the empty form.
    pub fn end_tag(self) -> Cow<'static, [u8]> {
        if self.0.kind.get() != Kind::ElementNode || self.written_empty() {
            return Cow::Borrowed(&[]);
        }
        let et = self.end_tag_();
        if !et.is_empty() {
            return Cow::Borrowed(et.as_bytes());
        }
        Cow::Owned(format!("</{}>", self.qname()).into_bytes())
    }

    /// StartTagModified reports whether the start tag as it will be written
    /// differs from the one parsed. Unlike Modified, it compares bytes, so a
    /// value set and then set back reports false. A node built in code always
    /// reports true.
    pub fn start_tag_modified(self) -> bool {
        if self.0.kind.get() != Kind::ElementNode || self.0.src.get().is_none() {
            return true;
        }
        *self.start_tag() != *self.start_tag_text().as_bytes()
    }

    /// writeStartTag rebuilds the start tag from its parts: each attribute keeps
    /// its leading whitespace, "=" spacing, quote and raw value.
    pub(crate) fn write_start_tag(self, buf: &mut String, empty: bool) {
        buf.push('<');
        buf.push_str(self.qname());
        if self.has(F_OWN_ATTRS) {
            for a in self.each_attr() {
                a.write(buf, self.source());
            }
        } else if self.0.src.get().is_some() {
            // The attributes as parsed: the bytes from the name to the
            // trailing whitespace.
            buf.push_str(&self.source()[self.name_end()..self.trail_at() as usize]);
        }
        buf.push_str(self.tag_trail());
        buf.push_str(if empty { "/>" } else { ">" });
    }

    /// StartTagWithout returns the start tag as StartTag does, with every
    /// attribute whose qualified name skip reports true left out together with
    /// its leading whitespace. The verifier compares start tags this way when a
    /// plan declared that some attributes may change. When skip leaves out
    /// nothing it equals StartTag.
    pub fn start_tag_without(self, skip: &mut dyn FnMut(&str) -> bool) -> Cow<'static, [u8]> {
        if self.0.kind.get() != Kind::ElementNode {
            return Cow::Borrowed(&[]);
        }
        if !self.each_attr().any(|a| skip(a.name)) {
            return self.start_tag();
        }
        let mut buf = String::from("<");
        buf.push_str(self.qname());
        for a in self.each_attr() {
            if !skip(a.name) {
                a.write(&mut buf, self.source());
            }
        }
        buf.push_str(self.tag_trail());
        buf.push_str(if self.written_empty() { "/>" } else { ">" });
        Cow::Owned(buf.into_bytes())
    }
}
