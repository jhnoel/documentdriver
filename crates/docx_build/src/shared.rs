use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// DirectFormat is the formatting the HTML can carry that run properties
/// rpr set directly (the inverse of runPropertiesOf): character style, bold, italic,
/// underline, strike, vertical alignment, highlight, colour, size and the
/// ascii font. A property switched off explicitly (w:b w:val="0") is a
/// reset. Properties the HTML cannot carry are not part of it, nor is a
/// value read leaves out (model.BadRunValue).
pub fn direct_format(rpr: impl Into<Option<Node>>) -> docx_html::Fmt {
    todo!()
}

/// SharedFormat is the direct formatting every text run of paragraph p
/// shares (docxdriver's with_shared_run_format, from the runs' own
/// properties rather than through the projection): read shows it on the
/// paragraph and leaves the text bare, so bare text in a replacement
/// keeps it. Runs inside nested stories do not count; a paragraph without
/// text runs shares nothing.
pub fn shared_format(p: Node) -> docx_html::Fmt {
    todo!()
}

/// intersect returns the format common to both a and b.
pub(crate) fn intersect(a: &docx_html::Fmt, b: &docx_html::Fmt) -> docx_html::Fmt {
    todo!()
}

/// WithBase gives every character atom the formatting of base where its
/// own leaves a property unset (docxdriver's with_shared_run_format: a
/// piece's own formatting, an explicit reset included, wins).
pub fn with_base(atoms: &[docx_html::Atom], base: &docx_html::Fmt) -> Vec<docx_html::Atom> {
    todo!()
}
