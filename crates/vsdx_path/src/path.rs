use geom::Pt;
use gostd::math::{greatest, least};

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
    let n = pts.len() as i64;
    if n < 2 || closed && n < 3 {
        return Vec::new();
    }
    let at = |i: i64| {
        pts[if closed {
            i.rem_euclid(n)
        } else {
            i.clamp(0, n - 1)
        } as usize]
    };
    let count = if closed { n } else { n - 1 };
    (0..count)
        .map(|i| {
            let (p0, p1, p2, p3) = (at(i - 1), at(i), at(i + 1), at(i + 2));
            Seg {
                c1: Pt {
                    x: p1.x + (p2.x - p0.x) / 6.0,
                    y: p1.y + (p2.y - p0.y) / 6.0,
                },
                c2: Pt {
                    x: p2.x - (p3.x - p1.x) / 6.0,
                    y: p2.y - (p3.y - p1.y) / 6.0,
                },
                end: p2,
            }
        })
        .collect()
}

/// Tolerance is how far apart, in relative units, two stored numbers may
/// be and still count as equal when a path is recognised: far below any
/// visible difference, far above the rounding of a shortest-form float.
pub const TOLERANCE: f64 = 1e-09;

/// near reports whether a and b are within Tolerance in both axes.
pub(crate) fn near(a: geom::Pt, b: geom::Pt) -> bool {
    (a.x - b.x).abs() <= TOLERANCE && (a.y - b.y).abs() <= TOLERANCE
}

/// Bounds returns the smallest axis-aligned box holding pts, as its
/// minimum and maximum corners; pts must not be empty.
pub fn bounds(pts: &[geom::Pt]) -> (geom::Pt, geom::Pt) {
    let (mut lo, mut hi) = (pts[0], pts[0]);
    for p in &pts[1..] {
        lo = Pt {
            x: least(lo.x, p.x),
            y: least(lo.y, p.y),
        };
        hi = Pt {
            x: greatest(hi.x, p.x),
            y: greatest(hi.y, p.y),
        };
    }
    (lo, hi)
}

/// Normalize returns the points a path of kind stores for pts: when
/// closed and the last point repeats the first (within Tolerance), the
/// repeat is dropped, since a closed path returns to its start itself.
pub fn normalize(pts: &[geom::Pt], closed: bool) -> Vec<geom::Pt> {
    match pts {
        [first, rest @ .., last] if closed && near(*first, *last) => pts[..=rest.len()].to_vec(),
        _ => pts.to_vec(),
    }
}

/// MinPoints is the fewest points an open (2) or closed (3) path takes.
pub fn min_points(closed: bool) -> i64 {
    if closed { 3 } else { 2 }
}

#[cfg(test)]
#[path = "path_test.rs"]
mod tests;
