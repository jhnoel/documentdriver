use crate::*;
use ooxml_tree::Document;
use ooxml_tree::Node;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// The geom names of the forms, as plans write them and read shows them.
pub const RECT: &str = "rect";

pub const ELLIPSE: &str = "ellipse";

pub const POLYLINE: &str = "polyline";

pub const CURVE: &str = "curve";

/// Seg is one cubic Bézier segment of a curve: its two control points
/// and its end point; it starts where the previous segment ends.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Seg {
    pub c1: geom::Pt,
    pub c2: geom::Pt,
    pub end: geom::Pt,
}

/// CurveSegs returns the cubic Bézier segments of the uniform
/// Catmull-Rom spline through pts (tension 1/2: the tangent at a point
/// is half the chord between its neighbours), which passes through
/// every point. An open curve has len(pts)-1 segments and takes the
/// tangent at each end from its one neighbour (the end point stands in
/// for its missing neighbour); a closed curve has len(pts) segments,
/// the last ending at pts[0], and wraps the neighbours around. Fewer
/// than two points (three when closed) give no segments.
pub fn curve_segs(pts: &[geom::Pt], closed: bool) -> Vec<Seg> {
    todo!()
}

/// Tolerance is how far apart, in relative units, two stored numbers may
/// be and still count as equal when a path is recognised: far below any
/// visible difference, far above the rounding of a shortest-form float.
pub const TOLERANCE: f64 = 1e-09;

/// near reports whether a and b are within Tolerance in both axes.
pub(crate) fn near(a: geom::Pt, b: geom::Pt) -> bool {
    todo!()
}

/// Bounds returns the smallest axis-aligned box holding pts, as its
/// minimum and maximum corners; pts must not be empty.
pub fn bounds(pts: &[geom::Pt]) -> (geom::Pt, geom::Pt) {
    todo!()
}

/// Normalize returns the points a path of kind stores for pts: when
/// closed and the last point repeats the first (within Tolerance), the
/// repeat is dropped, since a closed path returns to its start itself.
pub fn normalize(pts: &[geom::Pt], closed: bool) -> Vec<geom::Pt> {
    todo!()
}

/// MinPoints is the fewest points an open (2) or closed (3) path takes.
pub fn min_points(closed: bool) -> i64 {
    todo!()
}
