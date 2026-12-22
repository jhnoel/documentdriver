use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DecodeText decodes raw character data as an XML processor does: the
/// five predefined entities and character references are expanded, and
/// CRLF and a lone CR become LF. A reference that is not one of those is
/// kept as written. It returns raw itself, without a copy, when there is
/// nothing to decode; otherwise it allocates the result once.
pub fn decode_text<'a>(raw: &'a str) -> std::borrow::Cow<'a, str> {
    todo!()
}

/// DecodeAttr decodes a raw attribute value as an XML processor does:
/// as DecodeText, and literal tab, line feed and carriage return become
/// spaces (CDATA attribute-value normalisation; CRLF is one space). It
/// returns raw itself when there is nothing to decode; otherwise it
/// allocates the result once.
pub fn decode_attr<'a>(raw: &'a str) -> std::borrow::Cow<'a, str> {
    todo!()
}

/// decode is DecodeText (attr false) and DecodeAttr (attr true): it expands
/// references and normalises line ends, and for an attribute also turns tab,
/// line feed and carriage return into spaces. It returns raw itself when
/// nothing changes.
pub(crate) fn decode(raw: &str, attr: bool) -> String {
    todo!()
}

/// refAt parses the reference starting at b[0] == '&': its length with
/// the ';', the character it denotes, and false when it is not a
/// predefined entity or a character reference to a legal XML character.
pub(crate) fn ref_at(b: &str) -> Option<(i64, String)> {
    todo!()
}

/// allHex reports whether every byte of s is an ASCII hexadecimal digit
/// (true for "": callers check the length).
pub(crate) fn all_hex(s: &str) -> bool {
    todo!()
}

/// allDigits reports whether every byte of s is an ASCII decimal digit
/// (true for "": callers check the length).
pub(crate) fn all_digits(s: &str) -> bool {
    todo!()
}

/// EscapeText escapes s for use as character data: '&', '<' and '>' as
/// entities, and a carriage return as "&#13;" (a parser would otherwise
/// normalise it away). It returns s itself when nothing needs escaping;
/// otherwise it allocates the result once.
pub fn escape_text<'a>(s: &'a str) -> std::borrow::Cow<'a, str> {
    todo!()
}

/// EscapeAttr escapes s for use as an attribute value delimited by quote
/// (a double or a single quote): '&', '<', '>' and the quote as entities, and tab, line
/// feed and carriage return as character references, so that they
/// survive attribute-value normalisation. The other quote is kept. It
/// returns s itself when nothing needs escaping; otherwise it allocates
/// the result once.
pub fn escape_attr<'a>(s: &'a str, quote: u8) -> std::borrow::Cow<'a, str> {
    todo!()
}

/// EscapeAttrMinimal is EscapeAttr without escaping '>', which an
/// attribute value may hold as it is: for rewriting values whose '>'
/// the input wrote bare. It returns s itself when nothing needs
/// escaping; otherwise it allocates the result once.
pub fn escape_attr_minimal<'a>(s: &'a str, quote: u8) -> std::borrow::Cow<'a, str> {
    todo!()
}

/// escapeAttr is EscapeAttr (gt true) and EscapeAttrMinimal (gt false): it
/// escapes s for an attribute value delimited by quote, writing '>' as an
/// entity only when gt is set. It returns s itself when nothing needs
/// escaping.
pub(crate) fn escape_attr_(s: &str, quote: u8, gt: bool) -> String {
    todo!()
}
