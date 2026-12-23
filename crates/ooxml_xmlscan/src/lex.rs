use crate::*;
use gostd::strings::bytes;

gostd::sentinel! {
    /// ErrSyntax is returned when the bytes at a position are not a token
    /// this package can read: the source is not well formed there, or the
    /// position is not a token boundary.
    pub fn err_syntax = "xmlscan: not a token boundary"
}

/// BOM is the UTF-8 byte order mark. A part may start with one, which is no
/// part of its content: next gives it in the Text token at offset 0.
pub const BOM: &str = "\u{feff}";

/// Kind is the kind of a Token.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
#[repr(u8)]
pub enum Kind {
    #[default]
    Text = 0,
    StartTag = 1,
    EmptyTag = 2,
    EndTag = 3,
    Comment = 4,
    CData = 5,
    PI = 6,
    Doctype = 7,
}

impl Kind {
    /// String returns the kind's name, for messages.
    pub fn string(self) -> &'static str {
        match self {
            Kind::Text => "text",
            Kind::StartTag => "start tag",
            Kind::EmptyTag => "empty tag",
            Kind::EndTag => "end tag",
            Kind::Comment => "comment",
            Kind::CData => "CDATA",
            Kind::PI => "processing instruction",
            Kind::Doctype => "doctype",
        }
    }
}

/// Token is one lexed node of a source string: src[Start:End]. For a tag,
/// NameEnd is the end of its qualified name, which starts at Start+1
/// (Start+2 for an end tag); it is 0 for the other kinds.
#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Token {
    pub kind: Kind,
    pub start: i64,
    pub end: i64,
    pub name_end: i64,
}

impl Token {
    /// IsElement reports whether t starts an element: a start or empty tag.
    pub fn is_element(self) -> bool {
        matches!(self.kind, Kind::StartTag | Kind::EmptyTag)
    }

    /// Name returns the qualified name of tag t as written ("" unless t is a
    /// tag). It does not allocate.
    pub fn name(self, src: &str) -> &str {
        let s = match self.kind {
            Kind::StartTag | Kind::EmptyTag => self.start + 1,
            Kind::EndTag => self.start + 2,
            _ => return "",
        };
        if s < 0 || s > self.name_end {
            return "";
        }
        src.get(s as usize..self.name_end as usize).unwrap_or("")
    }

    /// Local returns the local part of tag t's name (the part after the
    /// prefix; "" unless t is a tag). It does not allocate.
    pub fn local(self, src: &str) -> &str {
        let n = self.name(src);
        match n.as_bytes().iter().position(|&c| c == b':') {
            Some(i) => &n[i + 1..],
            None => n,
        }
    }
}

/// Next returns the token that starts at offset i of src. src should be
/// bytes tree.Check accepts (or a run of whole nodes of such bytes); a
/// position that does not start a token Next can read, or i outside src,
/// is ErrSyntax. Next does not allocate; the token is a span of src.
///
/// A walk over a part is
///
/// ```
/// # fn walk(src: &str) -> gostd::Result<()> {
/// let mut i = 0;
/// while i < src.len() as i64 {
///     let t = ooxml_xmlscan::next(src, i)?;
///     // ...
///     i = t.end;
/// }
/// # Ok(())
/// # }
/// ```
///
/// Text runs to the next '<'. A tag's name, attributes (whitespace before
/// each, a name, '=', a quoted value without '<') and close are checked;
/// a comment, CDATA section or processing instruction runs to its
/// terminator; a DOCTYPE skips quoted strings and an internal subset as
/// tree does. Any other "<!" is ErrSyntax, as tree refuses it.
pub fn next(src: &str, i: i64) -> std::result::Result<Token, gostd::Error> {
    let b = src.as_bytes();
    let Some(rest) = usize::try_from(i).ok().and_then(|i| b.get(i..)) else {
        return Err(err_syntax());
    };
    let i = i as usize;
    match rest {
        [] | [b'<'] => Err(err_syntax()),
        [b'<', b'!', ..] => {
            if rest.starts_with(b"<!--") {
                until(src, i, 4, "-->", Kind::Comment)
            } else if rest.starts_with(b"<![CDATA[") {
                until(src, i, 9, "]]>", Kind::CData)
            } else if rest.starts_with(b"<!DOCTYPE") {
                doctype(src, i)
            } else {
                Err(err_syntax())
            }
        }
        [b'<', b'?', ..] => until(src, i, 2, "?>", Kind::PI),
        [b'<', b'/', ..] => end_tag(src, i),
        [b'<', ..] => start_tag(src, i),
        _ => Ok(token(
            Kind::Text,
            i,
            bytes::index_byte(rest, b'<').map_or(b.len(), |j| i + j),
            0,
        )),
    }
}

/// until reads a token of kind k that starts at i, whose body begins skip
/// bytes in and ends with end.
pub(crate) fn until(
    src: &str,
    i: usize,
    skip: usize,
    end: &str,
    k: Kind,
) -> std::result::Result<Token, gostd::Error> {
    let j = bytes::index(&src.as_bytes()[i + skip..], end.as_bytes()).ok_or_else(err_syntax)?;
    Ok(token(k, i, i + skip + j + end.len(), 0))
}

/// doctype reads a DOCTYPE declaration at i, skipping quoted strings and
/// an internal subset (with its comments), as tree's scanDoctype does.
pub(crate) fn doctype(src: &str, i: usize) -> std::result::Result<Token, gostd::Error> {
    let b = src.as_bytes();
    let mut depth = 0i64;
    let mut quote = 0;
    let mut k = i + "<!DOCTYPE".len();
    while k < b.len() {
        let c = b[k];
        if quote != 0 {
            if c == quote {
                quote = 0;
            }
        } else if c == b'"' || c == b'\'' {
            quote = c;
        } else if depth > 0 && b[k..].starts_with(b"<!--") {
            let end = bytes::index(&b[k + 4..], b"-->").ok_or_else(err_syntax)?;
            k += 4 + end + 2;
        } else if c == b'[' {
            depth += 1;
        } else if c == b']' {
            depth -= 1;
        } else if c == b'>' && depth == 0 {
            return Ok(token(Kind::Doctype, i, k + 1, 0));
        }
        k += 1;
    }
    Err(err_syntax())
}

/// nameAt returns the end of the name that starts at k: the first byte
/// that is whitespace, '>' or '/', or -1 when the name is empty, runs off
/// the end, or holds a byte no tag name can ('<', '=', a quote).
pub(crate) fn name_at(src: &str, k: usize) -> Option<usize> {
    let name = src.as_bytes().get(k..)?;
    let n = name
        .iter()
        .position(|&c| matches!(c, b'>' | b'/' | b'<' | b'=' | b'"' | b'\'') || is_space(c))?;
    (n > 0 && !matches!(name[n], b'<' | b'=' | b'"' | b'\'')).then_some(k + n)
}

/// endTag reads "</name S?>" at i.
pub(crate) fn end_tag(src: &str, i: usize) -> std::result::Result<Token, gostd::Error> {
    let b = src.as_bytes();
    let name_end = name_at(src, i + 2)
        .filter(|&ne| b[ne] != b'/')
        .ok_or_else(err_syntax)?;
    let k = skip_space(b, name_end);
    if b.get(k) != Some(&b'>') {
        return Err(err_syntax());
    }
    Ok(token(Kind::EndTag, i, k + 1, name_end))
}

/// startTag reads a start or empty-element tag at i, checking each
/// attribute.
pub(crate) fn start_tag(src: &str, i: usize) -> std::result::Result<Token, gostd::Error> {
    let b = src.as_bytes();
    let name_end = name_at(src, i + 1).ok_or_else(err_syntax)?;
    let mut k = name_end;
    loop {
        let ws = k;
        k = skip_space(b, k);
        match b.get(k) {
            None => return Err(err_syntax()),
            Some(b'>') => return Ok(token(Kind::StartTag, i, k + 1, name_end)),
            Some(b'/') => {
                if b.get(k + 1) == Some(&b'>') {
                    return Ok(token(Kind::EmptyTag, i, k + 2, name_end));
                }
                return Err(err_syntax());
            }
            Some(_) => {}
        }
        if k == ws {
            return Err(err_syntax()); // attributes are separated by whitespace
        }
        k = attr_at(src, ws, k).ok_or_else(err_syntax)?.end() as usize;
    }
}

/// ElementEnd returns, for the start tag t of src, the offset where its
/// matching end tag starts (the end of its content) and the offset just
/// past that end tag, counting nested elements; for an empty tag, t.End
/// twice. Any other token, an unclosed element or an end tag whose name
/// is not t's is ErrSyntax. It does not allocate.
pub fn element_end(src: &str, t: Token) -> std::result::Result<(i64, i64), gostd::Error> {
    match t.kind {
        Kind::EmptyTag => return Ok((t.end, t.end)),
        Kind::StartTag => {}
        _ => return Err(err_syntax()),
    }
    let mut depth = 1i64;
    let mut i = t.end;
    while i < src.len() as i64 {
        let c = next(src, i)?;
        match c.kind {
            Kind::StartTag => depth += 1,
            Kind::EndTag => {
                depth -= 1;
                if depth == 0 {
                    if c.name(src) != t.name(src) {
                        return Err(err_syntax());
                    }
                    return Ok((c.start, c.end));
                }
            }
            _ => {}
        }
        i = c.end;
    }
    Err(err_syntax())
}

/// Builds a token from byte offsets.
#[inline(always)]
fn token(kind: Kind, start: usize, end: usize, name_end: usize) -> Token {
    Token {
        kind,
        start: start as i64,
        end: end as i64,
        name_end: name_end as i64,
    }
}
