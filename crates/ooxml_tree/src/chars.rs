use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// refAt parses the reference starting at b[0] == '&'. It returns its length
/// including the ';', the character(s) it denotes, and ok=false if it is not
/// a predefined entity or a legal character reference. checkRefs uses it to
/// validate references in text and attribute values: xmlscan's decoders keep
/// a malformed reference as written and cannot validate one, so this stays
/// with the tokenizer (it decodes nothing callers read).
pub(crate) fn ref_at(b: &str) -> Option<(i64, String)> {
    todo!()
}

/// allHex reports whether every byte of s is a hexadecimal digit.
pub(crate) fn all_hex(s: &str) -> bool {
    todo!()
}

/// allDigits reports whether every byte of s is a decimal digit.
pub(crate) fn all_digits(s: &str) -> bool {
    todo!()
}

/// EscapeText escapes s for use as character data.
pub fn escape_text(s: &str) -> Vec<u8> {
    todo!()
}
