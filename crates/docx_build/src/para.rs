use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Para is one paragraph of block HTML: its open-tag data and its atoms.
#[derive(Clone, Default)]
pub struct Para {
    pub attrs: docx_html::ParaAttrs,
    pub atoms: Vec<docx_html::Atom>,
}

/// Paragraphs splits items into paragraphs. Table structure is refused
/// (create builds tables through Blocks; the operations have their own
/// table lowering), as are revision markup and list markers a new
/// paragraph cannot carry. List membership rides in Attrs.List
/// (Lists.Apply writes it); a list item of several paragraphs and a level
/// past the ninth are refused.
pub fn paragraphs(items: &[docx_html::Item]) -> std::result::Result<Vec<Para>, gostd::Error> {
    todo!()
}

/// StyleOf is the paragraph style a paragraph's open tag names: Heading1
/// to Heading6 for h1 to h6, a <p>'s class, or "" for none.
pub fn style_of(a: &docx_html::ParaAttrs) -> String {
    todo!()
}

/// Properties gives paragraph p (placed, held by h) the properties its
/// open tag asks for: the style (StyleOf), the paragraph CSS
/// (alignment, spacing, indentation) and the character-unit indents
/// (data-indent-chars, in the part's names: w:startChars in Strict).
/// Each property goes where the schema puts it in w:pPr (docxdriver
/// wrote w:jc before w:spacing and w:ind, against CT_PPrBase's order),
/// its lengths in the form of the part's
/// conformance class (ClassLengths). Nothing is written for a plain <p>.
pub fn properties(h: &ooxml_edit::Handle, p: impl Into<Option<Node>>, a: &docx_html::ParaAttrs) -> std::result::Result<(), gostd::Error> {
    todo!()
}
