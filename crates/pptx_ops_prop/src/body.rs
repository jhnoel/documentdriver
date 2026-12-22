use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// BodyVal is a text body's properties as the views show them (`text` in
/// --detail full): the stored value of each attribute of derive.BodyAttrs
/// ("" where not derived) and the autofit choice (mode, and for shrink the
/// stored fontScale and lnSpcReduction).
pub type BodyVal = pptx_show::Body;

// PORT: the Go variable pathBodyPr (body.go:18); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn path_body_pr() -> ooxml_edit::Path {
    todo!()
}

gostd::sentinel! {
    /// ErrNoTextBody is returned when body properties are written to a shape
    /// without a text body.
    pub fn err_no_text_body = "the shape has no text body"
}

/// Body returns the codec of a shape's text body properties, shown in
/// units u. Its read half is derive.ReadBodyAttr and derive.ReadAutofit
/// over the placeholder chain, as in the read model (a value found
/// nowhere is the one the specification implies, origin spec), and it
/// shows through show.BodyJSON, as the views do. A write compares
/// property by property in the shown form and sets only those that
/// differ, on the shape's own a:bodyPr: attributes, and the autofit choice
/// through Ensure (which replaces the choice's other element). The rest of
/// a:bodyPr keeps its bytes. An inherited value cannot be unset.
pub fn body(u: &Units) -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, pptx_show::Body, pptx_derive::Val<pptx_show::Body>> {
    todo!()
}

/// ReadBodyChain reads a text body's properties through an object's
/// placeholder chain, with each value's origin: the read half the read
/// model shares.
pub fn read_body_chain(chain: &[pptx_derive::Link]) -> (pptx_show::Body, std::collections::BTreeMap<String, pptx_derive::Origin>) {
    todo!()
}

/// readBody reads branch i's text body properties through its placeholder chain.
pub(crate) fn read_body(h: &pptx_ops_edit::Handle, i: i64) -> pptx_derive::Val<pptx_show::Body> {
    todo!()
}

/// shownBody is one value as shown, "" when not shown.
pub(crate) fn shown_body(key: &str, v: &str, num: &mut dyn FnMut(f64) -> String) -> String {
    todo!()
}

/// writeBody writes the wanted text body properties and autofit choice onto the shape.
pub(crate) fn write_body(h: &pptx_ops_edit::Handle, want: &pptx_show::Body, num: &mut dyn FnMut(f64) -> String) -> std::result::Result<(), gostd::Error> {
    todo!()
}
