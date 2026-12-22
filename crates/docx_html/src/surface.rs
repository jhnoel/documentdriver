use crate::*;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CanonicalizeNoteInner returns the canonical body of a footnote or endnote:
/// "" when blank, the bare text of a single plain one-line paragraph, and
/// otherwise the block markup with paragraph id/ord attributes removed.
pub fn canonicalize_note_inner(rendered: &str) -> String {
    todo!()
}

/// isASCIIAlnumByte reports whether c is an ASCII letter or digit.
pub(crate) fn is_ascii_alnum_byte(c: u8) -> bool {
    todo!()
}

/// StripParaAddressAttrs removes ` id="…"` and ` ord="…"` from every
/// paragraph (p, h1..h6) opening tag in markup, keeping everything else.
pub fn strip_para_address_attrs(markup: &str) -> String {
    todo!()
}

/// stripOneAttr removes attribute attr occurrences from tag markup.
pub(crate) fn strip_one_attr(tag: &str, attr: &str) -> String {
    todo!()
}
