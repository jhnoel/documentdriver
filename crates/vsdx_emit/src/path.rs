use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// checkPath refuses a path with too few points for closed or with a
/// point that is not finite.
pub(crate) fn check_path(pts: &[geom::Pt], closed: bool) -> std::result::Result<(), gostd::Error> {
    todo!()
}

/// writePathGeometry writes Geometry section ix of a polyline or curve
/// (one section per path) in the form path.Parse recognises: NoFill 1
/// when open and 0 when closed, NoLine, NoShow, NoSnap and NoQuickDrag 0, a RelMoveTo at the
/// first point, then for a polyline one RelLineTo per further point and
/// for a curve one RelCubBezTo per path.CurveSegs segment (X, Y the end,
/// A, B the first control point, C, D the second: MS-VSDX RelCubBezTo,
/// visio.xsd line 3767); a closed path ends with a row back at the
/// first point. Every cell is a plain value of relative units.
pub(crate) fn write_path_geometry(b: &mut String, kind: &str, pts: &[geom::Pt], closed: bool, ix: i64) {
    todo!()
}

/// writeRelRow writes one relative row at IX ix: X and Y of p, and with
/// seg its control points as A, B, C, D.
pub(crate) fn write_rel_row(b: &mut String, typ: &str, ix: i64, p: geom::Pt, seg: Option<&vsdx_path::Seg>) {
    todo!()
}
