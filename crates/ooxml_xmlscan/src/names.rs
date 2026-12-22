use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// IsSpace reports whether c is XML whitespace (the S production: space,
/// tab, line feed, carriage return).
pub fn is_space(c: u8) -> bool {
    todo!()
}

/// IsNameStart reports whether r may start an XML Name (NameStartChar,
/// XML 1.0 fifth edition).
pub fn is_name_start(r: char) -> bool {
    todo!()
}

/// IsNameChar reports whether r may continue an XML Name (NameChar).
pub fn is_name_char(r: char) -> bool {
    todo!()
}

/// IsXMLChar reports whether r is a legal XML 1.0 character (the Char
/// production). It is the one definition of the class: InvalidCharAt
/// and every format's check of text it stores or shows call it.
pub fn is_xml_char(r: char) -> bool {
    todo!()
}

/// ValidChars reports whether s is valid UTF-8 made only of characters
/// XML 1.0 allows (tab, line feed, carriage return and the ranges from
/// U+0020; no other control characters, surrogates, U+FFFE or U+FFFF).
pub fn valid_chars(s: &str) -> bool {
    todo!()
}

/// InvalidCharAt returns the byte offset of the first character of s
/// that XML 1.0 cannot hold (a control character other than tab, line
/// feed and carriage return, a surrogate, U+FFFE, U+FFFF, or a byte that
/// is not valid UTF-8), or -1 when every character can be stored. The
/// class is IsXMLChar's; the tokenizer runs it over every byte of every
/// part, so ASCII from U+0020 is passed without a call.
pub fn invalid_char_at(s: &str) -> i64 {
    todo!()
}

/// ValidName reports whether s is an XML Name.
pub fn valid_name(s: &str) -> bool {
    todo!()
}

/// ValidQName reports whether s is a qualified name (Namespaces in XML):
/// a Name with at most one colon, at neither end.
pub fn valid_q_name(s: &str) -> bool {
    todo!()
}
