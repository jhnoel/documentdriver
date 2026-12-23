use gostd::strings::same;
use ooxml_tree::Kind;
use ooxml_tree::Node;
use std::borrow::Cow;
use std::rc::Rc;

/// NSW is the WordprocessingML main namespace (transitional).
pub const NSW: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";

/// NSW14 is the Office 2010 wordprocessing extension namespace that
/// carries w14:paraId.
pub const NSW14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

/// NSMC is the markup-compatibility namespace.
pub const NSMC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";

/// NSStrictW is the ISO Strict WordprocessingML namespace. The read
/// model reads it as WordprocessingML (WordML); editing a Strict
/// document is refused by the operations (ErrStrict), never by read.
pub const NS_STRICT_W: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";

/// WordML is the WordprocessingML main namespace family, transitional then
/// Strict, as the edit core spells families.
pub fn word_ml() -> &'static ooxml_edit::NS {
    static NS: ooxml_edit::NS = ooxml_edit::NS {
        uris: &[NSW, NS_STRICT_W],
        prefix: "w",
        table: "w",
    };
    &NS
}

/// XML is a parsed part.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash)]
pub struct XML {
    pub doc: ooxml_tree::Document,
}

/// ParseXML parses a part into a private tree, from its bytes as written:
/// nothing is normalised in the tree, and the text accessor (TextContent)
/// normalises line ends as an XML processor would, so text is the same
/// as from the opc package's tree of the same part. A part that is not
/// well formed is an error reading "document.xml parse failed: parse error
/// at <line>:<column>: <what>", docxdriver's wording, positioned in the
/// line-end-normalised text as docxdriver's parser sees it.
///
/// UTF-16 rule: a part with a UTF-16 byte order mark is transcoded to UTF-8
/// first (its declared encoding then says UTF-8), as docxdriver's parser
/// reads UTF-16. Such a tree is the read model's own; the edit side's
/// working tree reads UTF-8 only and refuses the part (no corpus/lo part is
/// UTF-16).
pub fn parse_xml(b: &[u8]) -> std::result::Result<Rc<XML>, gostd::Error> {
    let b = utf16_to_utf8(b);
    match ooxml_tree::parse(&b) {
        Ok(doc) => Ok(Rc::new(XML { doc })),
        Err(_) => Err(parse_failure(&b)),
    }
}

/// parseFailure words the syntax error of b, a part that does not parse,
/// as docxdriver does: it parses the line-end-normalised bytes, so the
/// position is counted there.
pub(crate) fn parse_failure(b: &[u8]) -> gostd::Error {
    let b = utf16_to_utf8(b);
    let n = normalize_line_ends(&b);
    match ooxml_tree::parse(&n) {
        // Unreachable: line ends do not change well-formedness.
        Ok(_) => gostd::Error::of(ParseError {
            msg: "document.xml parse failed".to_string(),
            err: gostd::errorf!("tree: parse failed"),
        }),
        Err(err) => parse_error(&n, &err),
    }
}

/// isUTF16 reports whether b starts with a UTF-16 byte order mark.
pub(crate) fn is_utf16(b: &[u8]) -> bool {
    b.starts_with(&[0xFF, 0xFE]) || b.starts_with(&[0xFE, 0xFF])
}

/// utf16ToUTF8 transcodes a part with a UTF-16 byte order mark to UTF-8
/// and rewrites its XML declaration's encoding; other input is returned
/// unchanged. An odd trailing byte is dropped.
pub(crate) fn utf16_to_utf8(b: &[u8]) -> Cow<'_, [u8]> {
    let unit: fn([u8; 2]) -> u16 = if b.starts_with(&[0xFF, 0xFE]) {
        u16::from_le_bytes
    } else if b.starts_with(&[0xFE, 0xFF]) {
        u16::from_be_bytes
    } else {
        return Cow::Borrowed(b);
    };
    let units: Vec<u16> = b[2..].chunks_exact(2).map(|c| unit([c[0], c[1]])).collect();
    let out = gostd::unicode::utf16::decode(&units).into_bytes();
    if out.starts_with(b"<?xml")
        && let Some(end) = gostd::strings::bytes::index(&out, b"?>")
    {
        let mut fixed = declare_utf8(&out[..end]);
        fixed.extend_from_slice(&out[end..]);
        return Cow::Owned(fixed);
    }
    Cow::Owned(out)
}

/// declareUTF8 returns the XML declaration decl with the value of every
/// encoding pseudo-attribute (the word, white space around "=", and a value
/// between two quotes of either kind) replaced by UTF-8.
fn declare_utf8(decl: &[u8]) -> Vec<u8> {
    const WORD: &[u8] = b"encoding";
    let space = |mut i: usize| {
        while matches!(decl.get(i), Some(b'\t' | b'\n' | 0x0C | b'\r' | b' ')) {
            i += 1;
        }
        i
    };
    let quote = |c: &u8| matches!(c, b'"' | b'\'');
    // The span of the value starting after the word at i, quotes excluded.
    let value = |i: usize| {
        let eq = space(i + WORD.len());
        if decl.get(eq) != Some(&b'=') {
            return None;
        }
        let open = space(eq + 1);
        if !decl.get(open).is_some_and(quote) {
            return None;
        }
        let len = decl[open + 1..].iter().position(&quote)?;
        Some((open + 1, open + 1 + len))
    };
    let mut out = Vec::with_capacity(decl.len());
    let mut i = 0;
    while i < decl.len() {
        if decl[i..].starts_with(WORD)
            && let Some((start, end)) = value(i)
        {
            out.extend_from_slice(&decl[i..start]);
            out.extend_from_slice(b"UTF-8");
            out.push(decl[end]);
            i = end + 1;
            continue;
        }
        out.push(decl[i]);
        i += 1;
    }
    out
}

/// normalizeLineEnds applies XML end-of-line handling to raw bytes (for
/// error positions and CDATA text), except for UTF-16 input (by its byte
/// order mark).
pub(crate) fn normalize_line_ends(b: &[u8]) -> Cow<'_, [u8]> {
    if is_utf16(b) || !b.contains(&b'\r') {
        return Cow::Borrowed(b);
    }
    let mut out = Vec::with_capacity(b.len());
    let mut i = 0;
    while i < b.len() {
        if b[i] == b'\r' {
            if b.get(i + 1) == Some(&b'\n') {
                i += 1;
            }
            out.push(b'\n');
        } else {
            out.push(b[i]);
        }
        i += 1;
    }
    Cow::Owned(out)
}

impl XML {
    /// Root returns the document element, or nil.
    pub fn root(&self) -> Option<Node> {
        self.doc.root()
    }

    /// Body returns the w:body child of the document element, or nil.
    pub fn body(&self) -> Option<Node> {
        child_w(self.root()?, "body")
    }
}

/// IsElement reports whether n is an element.
#[inline]
pub fn is_element(n: impl Into<Option<Node>>) -> bool {
    n.into().is_some_and(|n| n.kind() == Kind::ElementNode)
}

/// IsW reports whether n is the WordprocessingML element local: its local
/// name is local and it is in the WordML family (transitional or Strict)
/// or in no namespace.
#[inline]
pub fn is_w(n: impl Into<Option<Node>>, local: &str) -> bool {
    n.into()
        .is_some_and(|n| is_element(n) && n.local_is(local) && in_word_space(n))
}

/// in_word_space reports whether element n is in the WordML family of
/// word_ml, spelled out since this runs per node, or in no namespace.
pub(crate) fn in_word_space(n: Node) -> bool {
    let space = n.space();
    space.is_empty() || same(space, NSW) || same(space, NS_STRICT_W)
}

/// IsLocal reports whether n is an element with local name local, in any
/// namespace.
#[inline]
pub fn is_local(n: impl Into<Option<Node>>, local: &str) -> bool {
    n.into().is_some_and(|n| is_element(n) && n.local_is(local))
}

/// Attr returns the value of n's first attribute whose local name is local,
/// whatever its prefix (namespace declarations count, by the declared
/// prefix: xmlns:w has local name w).
pub fn attr(n: impl Into<Option<Node>>, local: &str) -> Option<Cow<'static, str>> {
    let n = n.into().filter(|&n| is_element(n))?;
    n.attrs_seq()
        .find(|(name, _)| same(attr_local(name), local))
        .map(|(_, value)| value)
}

/// AttrOr returns Attr's value, or "" when the attribute is absent.
pub fn attr_or(n: impl Into<Option<Node>>, local: &str) -> Cow<'static, str> {
    attr(n, local).unwrap_or_default()
}

/// attrLocal returns the local part of qualified name q after its last colon.
pub(crate) fn attr_local(q: &str) -> &str {
    // A name is a few bytes: looking at each beats a search.
    let colon = q.bytes().rposition(|c| c == b':');
    colon.and_then(|i| q.get(i + 1..)).unwrap_or(q)
}

/// ChildW returns the first element child of n that IsW local, or nil.
pub fn child_w(n: Node, local: &str) -> Option<Node> {
    n.children_seq().find(|&c| is_w(c, local))
}

/// ChildLocal returns the first element child of n with local name local,
/// or nil.
pub fn child_local(n: Node, local: &str) -> Option<Node> {
    n.children_seq().find(|&c| is_local(c, local))
}

/// TextContent returns the character data of n and all its descendants, in
/// document order, with line ends normalised (CRLF and lone CR become LF)
/// as an XML processor would: the tree decodes text nodes so, and CDATA is
/// normalised here. Trees hold the original bytes; this is the one place
/// the read model normalises.
pub fn text_content(n: Node) -> Cow<'static, str> {
    match n.kind() {
        Kind::TextNode => return n.data(),
        Kind::CDataNode => return normalize_cr(n.data()),
        _ => {}
    }
    // Text under one node, the usual case, is not copied.
    let mut out = Cow::Borrowed("");
    n.walk(&mut |c| {
        let piece = match c.kind() {
            Kind::TextNode => c.data(),
            Kind::CDataNode => normalize_cr(c.data()),
            _ => return true,
        };
        if out.is_empty() {
            out = piece;
        } else {
            out.to_mut().push_str(&piece);
        }
        true
    });
    out
}

/// normalizeCR turns CRLF and lone CR into LF.
pub(crate) fn normalize_cr(s: Cow<'static, str>) -> Cow<'static, str> {
    if !s.contains('\r') {
        return s;
    }
    Cow::Owned(s.replace("\r\n", "\n").replace('\r', "\n"))
}

/// Descendants returns the descendants of n (excluding n) in document
/// order that keep reports true for.
pub fn descendants(n: Node, keep: &mut dyn FnMut(Node) -> bool) -> Vec<Node> {
    let mut out = Vec::new();
    n.walk(&mut |c| {
        if c != n && keep(c) {
            out.push(c);
        }
        true
    });
    out
}

/// Within reports whether n is ancestor or inside it.
pub fn within(n: Node, ancestor: Node) -> bool {
    std::iter::successors(Some(n), |c| c.parent()).any(|c| c == ancestor)
}

/// NextElement returns the first element sibling after n, or nil (also
/// when n has no parent). It follows the tree's sibling links: time
/// proportional to the nodes it skips, no allocation.
pub fn next_element(n: Node) -> Option<Node> {
    std::iter::successors(n.next_sibling(), |s| s.next_sibling()).find(|&s| is_element(s))
}

/// PrevElement returns the last element sibling before n, or nil (also
/// when n has no parent). It follows the tree's sibling links: time
/// proportional to the nodes it skips, no allocation.
pub fn prev_element(n: Node) -> Option<Node> {
    std::iter::successors(n.prev_sibling(), |s| s.prev_sibling()).find(|&s| is_element(s))
}

/// parseError words a tree syntax error as docxdriver's parser does for the
/// two failures the corpus shows (a duplicate attribute and a mismatched end
/// tag); other failures keep the tree's description. The position is the
/// 1-based line and column (in characters) of the offending markup.
pub(crate) fn parse_error(src: &[u8], err: &gostd::Error) -> gostd::Error {
    let Some((mut msg, off)) =
        err.with_as(|se: &ooxml_tree::SyntaxError| (se.msg.clone(), se.offset))
    else {
        return gostd::errorf!(wrap err; "document.xml parse failed: {}", err);
    };
    let mut off = off.clamp(0, src.len() as i64) as usize;
    if let Some(name) = msg.strip_prefix("duplicate attribute ") {
        // Reported after the duplicate attribute's closing quote.
        msg = format!("duplicate attribute: '{name}'");
        let quotes = |c: &u8| matches!(c, b'"' | b'\'');
        if let Some(q) = src[off..].iter().position(quotes) {
            let quote = src[off + q];
            if let Some(e) = src[off + q + 1..].iter().position(|&c| c == quote) {
                off += q + 1 + e + 1;
            }
        }
    } else if let Some((found, open)) = msg
        .strip_prefix("end tag </")
        .and_then(|rest| rest.split_once("> does not match <"))
    {
        // Reported after the end tag's name.
        off += "</".len() + found.len();
        msg = format!(
            "mismatched end tag: expected </{}>, found </{found}>",
            open.strip_suffix('>').unwrap_or(open)
        );
    }
    let (line, col) = position(src, off as i64);
    gostd::Error::of(ParseError {
        msg: format!("document.xml parse failed: parse error at {line}:{col}: {msg}"),
        err: err.clone(),
    })
}

/// position returns the 1-based line and character column of offset off.
pub(crate) fn position(src: &[u8], off: i64) -> (i64, i64) {
    let before = &src[..off.clamp(0, src.len() as i64) as usize];
    let line = 1 + gostd::strings::bytes::count(before, b"\n");
    let start = gostd::strings::bytes::last_index_byte(before, b'\n').map_or(0, |i| i + 1);
    (
        line,
        gostd::unicode::utf8::rune_count(&before[start..]) as i64 + 1,
    )
}

/// ParseError is a part that is not well formed.
#[derive(Clone, Debug)]
pub struct ParseError {
    /// docxdriver's wording
    pub msg: String,
    /// the tree's syntax error
    pub err: gostd::Error,
}

impl gostd::ErrorValue for ParseError {
    fn message(&self) -> String {
        self.msg.clone()
    }
    fn unwrap_errors(&self) -> Vec<gostd::Error> {
        vec![self.err.clone()]
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_declaration() {
        let src = "<?xml version=\"1.0\" encoding = 'UTF-16' standalone=\"yes\"?>\r\n<a>h\u{e9} \u{1F600}</a>";
        let want = src.replace("UTF-16", "UTF-8");
        for le in [true, false] {
            let mut b = if le {
                vec![0xFF, 0xFE]
            } else {
                vec![0xFE, 0xFF]
            };
            for u in src.encode_utf16() {
                b.extend(if le { u.to_le_bytes() } else { u.to_be_bytes() });
            }
            b.push(b'x'); // an odd trailing byte is dropped
            assert_eq!(utf16_to_utf8(&b), want.as_bytes());
        }
        assert_eq!(
            declare_utf8(b"<?xml encoding encoding=\"a"),
            b"<?xml encoding encoding=\"a"
        );
        assert_eq!(
            declare_utf8(b"encoding='a\"encoding=\"\""),
            b"encoding='UTF-8\"encoding=\"UTF-8\""
        );
    }

    #[test]
    fn line_ends() {
        assert_eq!(&*normalize_line_ends(b"a\r\nb\rc\r\r\n"), b"a\nb\nc\n\n");
        assert_eq!(normalize_cr("a\r\nb\rc\r\r\n".into()), "a\nb\nc\n\n");
    }

    #[test]
    fn positions() {
        assert_eq!(position("a\nh\u{e9}x".as_bytes(), 5), (2, 3));
        assert_eq!(position(b"ab", 99), (1, 3));
        assert_eq!(position(b"ab", -1), (1, 1));
    }

    #[test]
    fn parse_error_wording() {
        let err = parse_xml(b"<a>\n  <b x=\"1\" x=\"2\"/></a>").unwrap_err();
        assert_eq!(
            err.to_string(),
            "document.xml parse failed: parse error at 2:17: duplicate attribute: 'x'"
        );
        assert!(err.find::<ParseError>().is_some());
        let err = parse_xml(b"<a><b></c></a>").unwrap_err();
        assert_eq!(
            err.to_string(),
            "document.xml parse failed: parse error at 1:10: mismatched end tag: expected </b>, found </c>"
        );
        assert!(err.find::<ooxml_tree::SyntaxError>().is_some());
        let err = parse_xml(b"<a>\r\n\r<b x=\"1\" x=\"2\"/></a>").unwrap_err();
        assert_eq!(
            err.to_string(),
            "document.xml parse failed: parse error at 3:15: duplicate attribute: 'x'"
        );
    }

    #[test]
    fn text_and_siblings() {
        let src = format!(
            "<w:document xmlns:w=\"{NSW}\">\r\n<w:body>\r<w:p>text<!--c--><?pi d?><w:r w:val=\"1\"/>\
             <w:t>a\r\nb\rc</w:t><w:t><![CDATA[d\r\ne]]></w:t>tail</w:p></w:body></w:document>"
        );
        let x = parse_xml(src.as_bytes()).unwrap();
        assert_eq!(x.doc.bytes(), src.as_bytes());
        let p = child_w(x.body().unwrap(), "p").unwrap();
        assert_eq!(text_content(p), "texta\nb\ncd\netail");
        let r = child_local(p, "r").unwrap();
        assert_eq!(attr_or(r, "val"), "1");
        assert_eq!(attr(r, "id"), None);
        assert_eq!(attr(x.root(), "w").as_deref(), Some(NSW));
        assert_eq!(prev_element(r), None);
        let t = next_element(r).unwrap();
        assert!(is_w(t, "t") && prev_element(t) == Some(r));
        assert_eq!(next_element(next_element(t).unwrap()), None);
        assert!(within(t, p) && !within(p, t));
        assert_eq!(descendants(p, &mut |n| is_w(n, "t")).len(), 2);
    }
}
