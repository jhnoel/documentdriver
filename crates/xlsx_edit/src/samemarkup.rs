use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// sameMarkup reports whether the XML fragments a and b read the same to
/// an XML processor: the same tokens in the same order, tags with the
/// same names and the same attributes in the same order with the same
/// decoded values, and character data that decodes the same (so &gt; and
/// >, or a CRLF and an LF, are the same; whitespace between tags is
/// compared as text). Comments, CDATA sections, processing instructions
/// and doctypes must match byte for byte. Text a fragment that does not
/// lex is never the same as anything. A sheet whose plan moved content
/// and moved it back reads the same as its input by this test, and gets
/// the input's bytes back (rulings R2(b)). Cost: one pass over each,
/// allocating only for a tag or a text whose bytes differ.
pub(crate) fn same_markup(a: &str, b: &str) -> bool {
    todo!()
}

/// sameToken reports whether token ta of a and token tb of b read the
/// same (sameMarkup's rule for one token).
pub(crate) fn same_token(a: &str, ta: ooxml_xmlscan::Token, b: &str, tb: ooxml_xmlscan::Token) -> bool {
    todo!()
}

/// sameAttrs reports whether the tags ta of a and tb of b have the same
/// attributes in the same order with the same decoded values.
pub(crate) fn same_attrs(a: &str, ta: ooxml_xmlscan::Token, b: &str, tb: ooxml_xmlscan::Token) -> bool {
    todo!()
}
