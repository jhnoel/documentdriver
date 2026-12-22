use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Poly is one flattened subpath: its points and whether it is closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Poly {
    pub pts: Vec<geom::Pt>,
    pub closed: bool,
}

/// maxCurveSteps bounds the pieces one cubic is cut into.
pub(crate) const MAX_CURVE_STEPS: i64 = 256;

/// Flatten turns p into polylines, cutting each cubic into straight
/// pieces no more than about tol from the curve (tol in the path's
/// units). A subpath without a move starts at the last point.
pub fn flatten(p: &Path, tol: f64) -> Vec<Poly> {
    todo!()
}

/// appendCubic appends the flattened cubic p0..p3 (without p0) to pts.
pub(crate) fn append_cubic(pts: &[geom::Pt], p0: geom::Pt, p1: geom::Pt, p2: geom::Pt, p3: geom::Pt, tol: f64) -> Vec<geom::Pt> {
    todo!()
}

/// Dash cuts the polylines into the "on" pieces of pattern (lengths in
/// points, alternating on and off, starting on; an odd count repeats,
/// as SVG's stroke-dasharray does) and returns them as one path of open
/// subpaths. An empty pattern, or one of zero length, returns the
/// polylines whole. The pattern restarts at each subpath.
pub fn dash(polys: &[Poly], pattern: &[f64]) -> Path {
    todo!()
}

/// lerpPt returns a + (b-a)*t.
pub(crate) fn lerp_pt(a: geom::Pt, b: geom::Pt, t: f64) -> geom::Pt {
    todo!()
}
