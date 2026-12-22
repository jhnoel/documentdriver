use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// GlueEnd is one glued end of a connector: the glue id as written, the
/// site index and, when the id names exactly one object on the slide, its
/// short id as the views show it.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct GlueEnd {
    pub raw_id: String,
    pub site: i64,
    pub short: String,
}

/// ShowGlue shows a glue end as the views do: "s12:3", "#17:3" when the
/// id does not name exactly one object, or "none".
pub fn show_glue(g: Option<&GlueEnd>) -> String {
    todo!()
}

// PORT: the Go variable pathCNvCxnSpPr (conn.go:34); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn path_c_nv_cxn_sp_pr() -> ooxml_edit::Path {
    todo!()
}

/// Glue returns the codec of a connector's start ("stCxn") or end
/// ("endCxn") glue. It reads the element as the read model does and
/// resolves the id with Workspace.ResolveGlue; a write sets the id and
/// site, or removes the glue for nil. The connector's geometry is not
/// touched: the agent supplies both glue and endpoints.
pub fn glue(el: &str) -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, GlueEnd, pptx_derive::Val<GlueEnd>> {
    todo!()
}

/// Ends are a connector's endpoints in slide space (EMU) and, for elbow
/// connectors, the direction of the first segment.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Ends {
    pub from: geom::Pt,
    pub to: geom::Pt,
    pub first: String,
}

/// Endpoints returns the endpoint codec of connectors with a tabulated
/// connector preset, shown in units u. Its read half is derive.
/// ConnectorGeom over the transform the read model reads. A write inverts
/// it with derive.ConnectorXfrm under each branch's parent map, keeping the
/// stored rotation and flips when they still express the endpoints (and
/// First), else rotation 0, or 90 degrees for First "v", and stores the
/// result in whole EMU. Adjust values (elbow and curve positions, as
/// fractions of the box) are kept.
pub fn endpoints(u: &Units) -> ooxml_edit::Codec<Rc<pptx_ops_edit::Handle>, Ends, pptx_derive::Val<Ends>> {
    todo!()
}

/// readEnds derives branch i's connector endpoints from its geometry and transform.
pub(crate) fn read_ends(h: &pptx_ops_edit::Handle, i: i64) -> pptx_derive::Val<Ends> {
    todo!()
}

/// LocalFrame returns the projected branch's local-to-slide map and its
/// stored extent, as the read model derives them.
pub fn local_frame(h: &pptx_ops_edit::Handle) -> std::result::Result<(geom::Affine, f64, f64), gostd::Error> {
    todo!()
}

/// writeEnds stores the wanted connector endpoints by inverting the connector geometry.
pub(crate) fn write_ends(h: &pptx_ops_edit::Handle, want: &Ends) -> std::result::Result<(), gostd::Error> {
    todo!()
}
