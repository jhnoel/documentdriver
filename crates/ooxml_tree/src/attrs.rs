use crate::*;
use gostd::strings::bytes::index_byte;
use ooxml_xmlscan::{decode_attr, is_space};
use std::cell::RefCell;

/// attr is one attribute as written: quote and raw, the value between the
/// quotes exactly as written (references undecoded); the whitespace before
/// the name and the "=" with any surrounding whitespace are spans of the
/// element's source, [lead0, lead1) and [eq0, eq1), or " " and "=" for an
/// attribute built in code (lead0 < 0).
#[derive(Copy, Clone, Default, PartialEq, Eq)]
pub(crate) struct Attr {
    pub(crate) name: &'static str,
    pub(crate) raw: &'static str,
    pub(crate) lead0: i32,
    pub(crate) lead1: i32,
    pub(crate) eq0: i32,
    pub(crate) eq1: i32,
    pub(crate) quote: u8,
}

/// builtAttr is an attribute set in code: one space before it, a bare "=".
pub(crate) fn built_attr(name: &'static str, quote: u8, raw: &'static str) -> Attr {
    Attr {
        name,
        raw,
        quote,
        lead0: -1,
        ..Attr::default()
    }
}

impl Attr {
    /// write writes a as it stands in a start tag of an element whose source
    /// is src.
    pub(crate) fn write(&self, buf: &mut String, src: &str) {
        if self.lead0 < 0 {
            buf.push(' ');
            buf.push_str(self.name);
            buf.push('=');
        } else {
            buf.push_str(&src[self.lead0 as usize..self.lead1 as usize]);
            buf.push_str(self.name);
            buf.push_str(&src[self.eq0 as usize..self.eq1 as usize]);
        }
        buf.push(char::from(self.quote));
        buf.push_str(self.raw);
        buf.push(char::from(self.quote));
    }
}

/// What a byte is in a name: 0 ends one, 1 is a letter, a digit, '-', '.' or
/// '_', 2 a colon, and 4 any other, which the name tables decide.
pub(crate) static NAME_BYTES: [u8; 256] = {
    let mut t = [4; 256];
    let mut c = 0;
    while c < 256 {
        t[c] = match c as u8 {
            b'a'..=b'z' | b'A'..=b'Z' | b'0'..=b'9' | b'-' | b'.' | b'_' => 1,
            b':' => 2,
            b'>' | b'/' | b'=' | b'<' | b'"' | b'\'' | b'?' | b' ' | b'\t' | b'\r' | b'\n' => 0,
            _ => 4,
        };
        c += 1;
    }
    t
};

impl Node {
    /// nameEnd returns the offset in the source just past the name in parsed
    /// element n's start tag, where its attributes begin.
    pub(crate) fn name_end(self) -> usize {
        let start = self.0.start.get() as usize + 1;
        let len = self.0.name_len.get();
        if len > 0 {
            return start + usize::from(len);
        }
        let tag = &self.source().as_bytes()[start..self.tag_end() as usize];
        start
            + tag
                .iter()
                .position(|&c| is_space(c) || c == b'>' || c == b'/')
                .unwrap_or(tag.len())
    }

    /// scanAttr reads the attribute of parsed element n's start tag that
    /// follows offset pos (an attribute's end, or nameEnd). ok is false when
    /// none does. The tag was checked when it was parsed, so it is well
    /// formed.
    pub(crate) fn scan_attr(self, pos: usize) -> Option<(Attr, usize)> {
        let s = self.source();
        let src = s.as_bytes();
        let lead = pos;
        let mut pos = pos;
        while is_space(src[pos]) {
            pos += 1;
        }
        if src[pos] == b'>' || src[pos] == b'/' {
            return None;
        }
        let name = pos;
        while !is_space(src[pos]) && src[pos] != b'=' {
            pos += 1;
        }
        let eq0 = pos;
        while src[pos] != b'"' && src[pos] != b'\'' {
            pos += 1;
        }
        let eq1 = pos;
        let quote = src[pos];
        pos += 1;
        let end = pos + index_byte(&src[pos..], quote)?;
        let a = Attr {
            name: &s[name..eq0],
            raw: &s[pos..end],
            quote,
            lead0: off(lead),
            lead1: off(name),
            eq0: off(eq0),
            eq1: off(eq1),
        };
        Some((a, end + 1))
    }

    /// raw_attr returns the value, as written, of element n's attribute with
    /// the qualified name qname: each_attr's, found without reading more of
    /// the other attributes than their names and where they end.
    pub(crate) fn raw_attr(self, qname: &str) -> Option<&'static str> {
        let d = self.0;
        if self.has(F_OWN_ATTRS) || d.kind.get() != Kind::ElementNode || d.src.get().is_none() {
            return self.each_attr().find(|a| a.name == qname).map(|a| a.raw);
        }
        let s = self.source();
        // The tag was checked when it was parsed, so it is well formed.
        let mut pos = self.name_end();
        loop {
            let rest = &s.as_bytes()[pos..];
            let name = rest.iter().position(|&c| !is_space(c))?;
            if matches!(rest[name], b'>' | b'/') {
                return None;
            }
            let rest = &rest[name..];
            let len = rest.iter().position(|&c| NAME_BYTES[usize::from(c)] == 0)?;
            let open = len + rest[len..].iter().position(|&c| c == b'"' || c == b'\'')?;
            let value = &rest[open + 1..];
            let end = index_byte(value, rest[open])?;
            let at = pos + name + open + 1;
            if &rest[..len] == qname.as_bytes() {
                return Some(&s[at..at + end]);
            }
            pos = at + end + 1;
        }
    }

    /// eachAttr iterates over the attributes of element n in document order.
    pub(crate) fn each_attr(self) -> AttrIter {
        let d = self.0;
        let own = self.has(F_OWN_ATTRS);
        if d.kind.get() != Kind::ElementNode || (!own && d.src.get().is_none()) {
            return AttrIter {
                n: None,
                own,
                pos: 0,
            };
        }
        AttrIter {
            n: Some(self),
            own,
            pos: if own { 0 } else { self.name_end() },
        }
    }

    /// firstAttr returns element n's first attribute.
    pub(crate) fn first_attr(self) -> Option<Attr> {
        self.each_attr().next()
    }

    /// ownAttrList makes n's attributes its own, read from its start tag the
    /// first time, and returns them for changing in place. The caller records the
    /// change with attrsChanged.
    pub(crate) fn own_attr_list(self) -> &'static RefCell<Vec<Attr>> {
        let x = self.ext();
        if !self.has(F_OWN_ATTRS) {
            x.attrs.replace(self.each_attr().collect());
            self.set(F_OWN_ATTRS, true);
        }
        &x.attrs
    }

    /// attrsChanged records a change to n's attributes (made in
    /// ownAttrList's slice, stored back in x.attrs).
    pub(crate) fn attrs_changed(self) {
        let ns: Vec<NsDecl> = self
            .each_attr()
            .filter_map(|a| {
                decl_of(a.name).map(|prefix| NsDecl {
                    prefix,
                    uri: keep_cow(decode_attr(a.raw)),
                })
            })
            .collect();
        self.set(F_DECLS, !ns.is_empty());
        self.ext().ns.replace(ns);
        self.set(F_TAG_DIRTY, true);
        self.mark_dirty();
    }
}
