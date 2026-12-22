use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// CNvPrText returns the codec of a cNvPr text attribute shown when not
/// empty: "descr" (alternative text) or "title". Its read half is the
/// attribute as written, as in the read model; "" is no text, and writing
/// "" removes the attribute.
pub fn c_nv_pr_text(attr: &str) -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, String, pptx_derive::Val<String>> {
    todo!()
}

/// Hidden returns the codec of cNvPr hidden, shown as the views show it
/// (true, or nothing for false). Its read half is derive.AttrBool with the
/// schema default false, as in the read model; true is written "1", and
/// false removes the attribute.
pub fn hidden() -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, bool, pptx_derive::Val<bool>> {
    todo!()
}

// PORT: the Go variable pathCNvSpPr (nv.go:64); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn path_c_nv_sp_pr() -> ooxml_edit::Path {
    todo!()
}

/// TxBox returns the codec of a shape's cNvSpPr txBox (PowerPoint's text
/// box), read and written as Hidden is.
pub fn tx_box() -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, bool, pptx_derive::Val<bool>> {
    todo!()
}

/// readFlag reads a boolean attribute with the schema default false, as
/// the read model does (derive.AttrBool, derive.OrDefault).
pub(crate) fn read_flag(n: impl Into<Option<Node>>, attr: &str) -> pptx_derive::Val<bool> {
    todo!()
}
