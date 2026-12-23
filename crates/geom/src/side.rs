use crate::{GeomBox, Pt};
use gostd::math;

/// sideTolerance is the slack, as a part of a box's width or height or as
/// a part of a quarter turn, within which a point is on a border between
/// two sides.
const SIDE_TOLERANCE: f64 = 1e-6;

/// Side returns which side of a shape's view box the view point pt, one of
/// its connection sites, is on, "top", "right", "bottom" or "left", and how far it is from
/// the middle of that side. The sides are those of the box as it stands:
/// top is the one that faces up once the box is flipped and rotated, and
/// at 45 degrees the one that faces up and right. A point nearer the
/// centre than any side, a corner, and a box without width or height give
/// None.
pub fn side(b: &GeomBox, pt: Pt) -> Option<(&'static str, f64)> {
    let local = b.matrix().invert()?.apply(pt);
    if !(b.w > 0.0 && b.h > 0.0) {
        return None;
    }
    let (mut u, mut v) = (local.x / b.w - 0.5, local.y / b.h - 0.5);
    if b.flip_h {
        u = -u;
    }
    if b.flip_v {
        v = -v;
    }
    let (au, av) = (u.abs(), v.abs());
    let near = 0.25 - SIDE_TOLERANCE;
    if !((au >= near || av >= near) && (au - av).abs() > SIDE_TOLERANCE) {
        return None;
    }
    // Clockwise from the top.
    let (at, off) = if av > au {
        let off = math::hypot(u * b.w, (av - 0.5) * b.h);
        (if v > 0.0 { 2 } else { 0 }, off)
    } else {
        let off = math::hypot((au - 0.5) * b.w, v * b.h);
        (if u > 0.0 { 1 } else { 3 }, off)
    };
    let turns = ((b.rot % 360.0 - 45.0) / 90.0 - SIDE_TOLERANCE).ceil() as i64;
    let name = ["top", "right", "bottom", "left"][(at + turns).rem_euclid(4) as usize];
    Some((name, off))
}

/// IsSide reports whether s is a name side gives.
pub fn is_side(s: &str) -> bool {
    matches!(s, "top" | "right" | "bottom" | "left")
}
