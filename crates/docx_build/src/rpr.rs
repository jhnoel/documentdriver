use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// runProperty is one w:rPr child a formatting asks for: its name and its
/// attributes (local name, value), "val" when it has one.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub(crate) struct RunProperty {
    pub(crate) local: String,
    pub(crate) attrs: Vec<[String; 2]>,
}

/// runPropertiesOf lists the run properties formatting f writes (docxdriver's
/// styles.rs append_rpr): bold, italic, underline (single), strike,
/// vertical alignment, highlight, explicit resets (w:b w:val="0" and so on
/// for a property the HTML switched off), colour, size in half-points and
/// font family (ascii and hAnsi). The list's order is irrelevant: each goes
/// where the schema's declaration order puts it.
pub(crate) fn run_properties_of(f: &docx_html::Fmt) -> Vec<RunProperty> {
    todo!()
}

/// fontSize is the w:val to write on w:sz element c for a size of v
/// twips (html.Fmt's): the one it holds when that already reads as v
/// ("10pt" for 200, "11.3pt" for 226: a stored size kept as it is), else
/// v in whole half points, in the form it holds or, with none, in the
/// form of the part's conformance class (model.FormatHalfPoints). A new
/// size that is not a whole number of half points is refused as content:
/// Word stores sizes in half points, and only the document can say that
/// the html sent such a size back unchanged.
pub(crate) fn font_size(c: impl Into<Option<Node>>, v: u32) -> std::result::Result<String, gostd::Error> {
    todo!()
}

/// runProperties gives run r (placed, held by h) the run properties of f:
/// a w:rPr where the schema puts it, and each property in it through
/// EnsureIn, so the children stand in the schema's declaration order.
/// The default formatting writes no w:rPr.
pub(crate) fn run_properties(h: &ooxml_edit::Handle, r: impl Into<Option<Node>>, f: &docx_html::Fmt) -> std::result::Result<(), gostd::Error> {
    todo!()
}
