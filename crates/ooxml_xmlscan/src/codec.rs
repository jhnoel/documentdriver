use crate::*;
use std::borrow::Cow;

/// DecodeText decodes raw character data as an XML processor does: the
/// five predefined entities and character references are expanded, and
/// CRLF and a lone CR become LF. A reference that is not one of those is
/// kept as written. It returns raw itself, without a copy, when there is
/// nothing to decode; otherwise it allocates the result once.
pub fn decode_text(raw: &str) -> Cow<'_, str> {
    if !any_byte(raw.as_bytes(), |c| c == b'&' || c == b'\r') {
        return Cow::Borrowed(raw);
    }
    Cow::Owned(decode(raw, false))
}

/// DecodeAttr decodes a raw attribute value as an XML processor does:
/// as DecodeText, and literal tab, line feed and carriage return become
/// spaces (CDATA attribute-value normalisation; CRLF is one space). It
/// returns raw itself when there is nothing to decode; otherwise it
/// allocates the result once.
pub fn decode_attr(raw: &str) -> Cow<'_, str> {
    if !any_byte(raw.as_bytes(), |c| {
        c == b'&' || c == b'\r' || c == b'\n' || c == b'\t'
    }) {
        return Cow::Borrowed(raw);
    }
    Cow::Owned(decode(raw, true))
}

/// decode is DecodeText (attr false) and DecodeAttr (attr true): it expands
/// references and normalises line ends, and for an attribute also turns tab,
/// line feed and carriage return into spaces. It returns raw itself when
/// nothing changes.
pub(crate) fn decode(raw: &str, attr: bool) -> String {
    let b = raw.as_bytes();
    let mut out = String::with_capacity(raw.len());
    let (mut i, mut copied) = (0, 0);
    while i < b.len() {
        let c = b[i];
        if !(c == b'&' || c == b'\r' || attr && (c == b'\n' || c == b'\t')) {
            i += 1;
            continue;
        }
        let (n, v) = match c {
            b'&' => match ref_at(&b[i..]) {
                Some(r) => r,
                None => {
                    i += 1;
                    continue;
                }
            },
            b'\r' => (
                if b.get(i + 1) == Some(&b'\n') { 2 } else { 1 },
                if attr { ' ' } else { '\n' },
            ),
            _ => (1, ' '),
        };
        out.push_str(&raw[copied..i]);
        out.push(v);
        i += n;
        copied = i;
    }
    out.push_str(&raw[copied..]);
    out
}

/// refAt parses the reference starting at b[0] == '&': its length with
/// the ';', the character it denotes, and false when it is not a
/// predefined entity or a character reference to a legal XML character.
pub(crate) fn ref_at(b: &[u8]) -> Option<(usize, char)> {
    let end = 1 + b.iter().take(64).skip(1).position(|&c| c == b';')?;
    let v = match &b[1..end] {
        b"amp" => '&',
        b"lt" => '<',
        b"gt" => '>',
        b"quot" => '"',
        b"apos" => '\'',
        [b'#', b'x', d @ ..] if !d.is_empty() && all_hex(d) => char_ref(d, 16)?,
        [b'#', d @ ..] if !d.is_empty() && all_digits(d) => char_ref(d, 10)?,
        _ => return None,
    };
    Some((end + 1, v))
}

/// allHex reports whether every byte of s is an ASCII hexadecimal digit
/// (true for "": callers check the length).
pub(crate) fn all_hex(s: &[u8]) -> bool {
    s.iter().all(u8::is_ascii_hexdigit)
}

/// allDigits reports whether every byte of s is an ASCII decimal digit
/// (true for "": callers check the length).
pub(crate) fn all_digits(s: &[u8]) -> bool {
    s.iter().all(u8::is_ascii_digit)
}

/// EscapeText escapes s for use as character data: '&', '<' and '>' as
/// entities, and a carriage return as "&#13;" (a parser would otherwise
/// normalise it away). It returns s itself when nothing needs escaping;
/// otherwise it allocates the result once.
pub fn escape_text(s: &str) -> Cow<'_, str> {
    if !any_byte(s.as_bytes(), |c| matches!(c, b'&' | b'<' | b'>' | b'\r')) {
        return Cow::Borrowed(s);
    }
    Cow::Owned(escape_with(s, |c| match c {
        b'&' => "&amp;",
        b'<' => "&lt;",
        b'>' => "&gt;",
        b'\r' => "&#13;",
        _ => "",
    }))
}

/// EscapeAttr escapes s for use as an attribute value delimited by quote
/// (a double or a single quote): '&', '<', '>' and the quote as entities, and tab, line
/// feed and carriage return as character references, so that they
/// survive attribute-value normalisation. The other quote is kept. It
/// returns s itself when nothing needs escaping; otherwise it allocates
/// the result once.
pub fn escape_attr(s: &str, quote: u8) -> Cow<'_, str> {
    escape_attr_(s, quote, true)
}

/// EscapeAttrMinimal is EscapeAttr without escaping '>', which an
/// attribute value may hold as it is: for rewriting values whose '>'
/// the input wrote bare. It returns s itself when nothing needs
/// escaping; otherwise it allocates the result once.
pub fn escape_attr_minimal(s: &str, quote: u8) -> Cow<'_, str> {
    escape_attr_(s, quote, false)
}

/// escapeAttr is EscapeAttr (gt true) and EscapeAttrMinimal (gt false): it
/// escapes s for an attribute value delimited by quote, writing '>' as an
/// entity only when gt is set. It returns s itself when nothing needs
/// escaping.
pub(crate) fn escape_attr_(s: &str, quote: u8, gt: bool) -> Cow<'_, str> {
    if !any_byte(s.as_bytes(), |c| {
        matches!(c, b'&' | b'<' | b'\t' | b'\n' | b'\r') || c == quote || gt && c == b'>'
    }) {
        return Cow::Borrowed(s);
    }
    Cow::Owned(escape_with(s, |c| match c {
        b'&' => "&amp;",
        b'<' => "&lt;",
        b'>' if gt => "&gt;",
        b'"' if quote == b'"' => "&quot;",
        b'\'' if quote == b'\'' => "&apos;",
        b'\t' => "&#9;",
        b'\n' => "&#10;",
        b'\r' => "&#13;",
        _ => "",
    }))
}

/// Returns the character the digits d (of the given base) denote, if it is
/// one XML allows.
fn char_ref(d: &[u8], base: u32) -> Option<char> {
    let mut v = 0u32;
    for &c in d {
        v = v
            .checked_mul(base)?
            .checked_add((c as char).to_digit(base)?)?;
    }
    char::from_u32(v).filter(|&r| is_xml_char(r))
}

/// Returns s with each byte `of` gives a replacement for ("" for none)
/// replaced by it. `of` is asked about ASCII bytes only.
fn escape_with(s: &str, of: impl Fn(u8) -> &'static str) -> String {
    let mut out = String::with_capacity(s.len() + 16);
    let mut copied = 0;
    for (i, &c) in s.as_bytes().iter().enumerate() {
        let e = if c.is_ascii() { of(c) } else { "" };
        if !e.is_empty() {
            out.push_str(&s[copied..i]);
            out.push_str(e);
            copied = i + 1;
        }
    }
    out.push_str(&s[copied..]);
    out
}

/// Reports whether `is` holds for any byte of b. It looks at whole blocks
/// without leaving early, so the compiler can test a block at once.
#[inline(always)]
pub fn any_byte(b: &[u8], is: impl Fn(u8) -> bool) -> bool {
    let (blocks, rest) = b.as_chunks::<16>();
    blocks
        .iter()
        .any(|k| k.iter().fold(false, |a, &c| a | is(c)))
        || rest.iter().any(|&c| is(c))
}
