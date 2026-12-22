use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// indentSide is the side of data-indent-chars each indent property is.
// PORT: the Go variable indentSide (replace_omitted.go:21); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn indent_side() -> std::collections::BTreeMap<String, Rc<dyn Fn(&docx_html::IndentChars) -> Rc<docx_html::Opt<i64>>>> {
    todo!()
}

/// declaredParagraphCSS is the set of paragraph properties the block
/// element a states: its style's declarations, and an indent its
/// data-indent-chars gives.
pub(crate) fn declared_paragraph_css(a: &docx_html::ParaAttrs) -> std::collections::BTreeMap<String, bool> {
    todo!()
}

/// omittedProperties returns the paragraph CSS properties, in sorted
/// order, that paragraph p sets directly, that read shows on it under
/// style (has false: the paragraph names none), and that the block
/// element a leaves out: their values (and, for an indent, its character
/// units) differ from what the paragraph inherits.
pub(crate) fn omitted_properties(a: &docx_html::ParaAttrs, p: Node, styles: &docx_view::Styles, style: &str, has: bool) -> Vec<String> {
    todo!()
}

/// indentChars parses a data-indent-chars value read shows ("" for
/// none); a value that does not parse counts as none.
pub(crate) fn indent_chars(s: &str) -> docx_html::IndentChars {
    todo!()
}

/// removeProperties removes from paragraph properties ppr, through h, the
/// attributes that set each of names directly (directParagraphAttrs; a
/// line height's w:lineRule goes with its w:line), and an element left
/// with no attribute and no content.
pub(crate) fn remove_properties(h: &ooxml_edit::Handle, ppr: Node, names: &[String]) -> std::result::Result<(), gostd::Error> {
    todo!()
}
