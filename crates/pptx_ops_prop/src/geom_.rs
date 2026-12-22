use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

gostd::sentinel! {
    /// ErrReadOnly is returned for properties shown but not yet writable.
    pub fn err_read_only = "not writable"
}

/// GeomVal is an object's geometry as the views show it: a preset with its
/// adjust values in stored order, or a custom geometry.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GeomVal {
    pub preset: String,
    pub adj: Vec<pptx_derive::Adjust>,
    pub custom: bool,
}

// PORT: the Go variable pathSpPr (geom.go:26); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn path_sp_pr() -> ooxml_edit::Path {
    todo!()
}

// PORT: the Go variable pathPrst (geom.go:27); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn path_prst() -> ooxml_edit::Path {
    todo!()
}

// PORT: the Go variable pathAvLst (geom.go:28); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn path_av_lst() -> ooxml_edit::Path {
    todo!()
}

/// Geometry returns the geometry codec. Its read half is derive.ReadGeom
/// over the object's inheritance chain, as in the read model. Writes go to
/// the object's own a:prstGeom: the preset name, then the adjust values
/// exactly as given (guides not in the value are removed, existing ones
/// keep their place, new ones are appended in the order given). A preset
/// written over a custom geometry replaces it (the explicit switch from
/// custGeom to prstGeom); custom geometry itself is written by Path.
pub fn geometry() -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, GeomVal, pptx_derive::Val<GeomVal>> {
    todo!()
}

/// readGeom reads branch i's geometry through its inheritance chain.
pub(crate) fn read_geom(h: &pptx_ops_edit::Handle, i: i64) -> pptx_derive::Val<GeomVal> {
    todo!()
}

/// own reports whether branch i has a geometry element of its own (not
/// inherited from a placeholder), and whether it is custom.
pub(crate) fn own_geom(h: &pptx_ops_edit::Handle, i: i64) -> (bool, bool) {
    todo!()
}

/// writeGeom writes the wanted preset geometry and its adjust values onto the object.
pub(crate) fn write_geom(h: &pptx_ops_edit::Handle, want: &GeomVal) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// writeAdj makes every branch's avLst hold exactly adj: guides not named
/// in adj are removed, existing ones get their formula, new ones are
/// appended in order. An object without guides and no avLst gets none.
pub(crate) fn write_adj(h: &pptx_ops_edit::Handle, adj: &[pptx_derive::Adjust]) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// Name returns the codec of the object's name (cNvPr name), shown as the
/// views show it.
pub fn name() -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, String, pptx_derive::Val<String>> {
    todo!()
}
