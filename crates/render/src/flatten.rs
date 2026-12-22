use crate::*;
use geom::Pt;
use gostd::math::{hypot, max, min, to_int};

/// Poly is one flattened subpath: its points and whether it is closed.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Poly {
    pub pts: Vec<Pt>,
    pub closed: bool,
}

/// maxCurveSteps bounds the pieces one cubic is cut into.
pub(crate) const MAX_CURVE_STEPS: i64 = 256;

/// MaxDashes bounds the pieces, on and off, Dash cuts one outline into: at
/// the finest pattern a line some hundred metres long.
pub const MAX_DASHES: i64 = 1_000_000;

/// Flatten turns p into polylines, cutting each cubic into straight
/// pieces no more than about tol from the curve (tol in the path's
/// units). A subpath without a move starts at the last point.
pub fn flatten(p: &Path, mut tol: f64) -> Vec<Poly> {
    if tol <= 0.0 {
        tol = 0.1;
    }
    let mut out = Vec::new();
    let mut cur: Vec<Pt> = Vec::new();
    let mut last = Pt::default();
    let mut flush = |cur: &mut Vec<Pt>, closed: bool| {
        let pts = std::mem::take(cur);
        if pts.len() > 1 || (closed && !pts.is_empty()) {
            out.push(Poly { pts, closed });
        }
    };
    for s in &p.0 {
        match s.op {
            b'M' => {
                flush(&mut cur, false);
                cur.push(s.p[0]);
                last = s.p[0];
            }
            b'L' => {
                if cur.is_empty() {
                    cur.push(last);
                }
                cur.push(s.p[0]);
                last = s.p[0];
            }
            b'C' => {
                if cur.is_empty() {
                    cur.push(last);
                }
                append_cubic(&mut cur, last, s.p[0], s.p[1], s.p[2], tol);
                last = s.p[2];
            }
            b'Z' => {
                if let Some(&first) = cur.first() {
                    flush(&mut cur, true);
                    last = first;
                }
            }
            _ => {}
        }
    }
    flush(&mut cur, false);
    out
}

/// appendCubic appends the flattened cubic p0..p3 (without p0) to pts.
pub(crate) fn append_cubic(pts: &mut Vec<Pt>, p0: Pt, p1: Pt, p2: Pt, p3: Pt, tol: f64) {
    // The control polygon's deviation bounds the curve's: n pieces
    // keep the error under tol (Wang's formula).
    let dx = max(
        (p0.x - 2.0 * p1.x + p2.x).abs(),
        (p1.x - 2.0 * p2.x + p3.x).abs(),
    );
    let dy = max(
        (p0.y - 2.0 * p1.y + p2.y).abs(),
        (p1.y - 2.0 * p2.y + p3.y).abs(),
    );
    let d = hypot(dx, dy);
    let mut n = 1;
    if d > 0.0 && d.is_finite() {
        n = to_int((3.0 * d / (4.0 * tol)).sqrt().ceil());
    }
    n = n.clamp(1, MAX_CURVE_STEPS);
    for i in 1..=n {
        let t = i as f64 / n as f64;
        let u = 1.0 - t;
        let (a, b, c, e) = (u * u * u, 3.0 * u * u * t, 3.0 * u * t * t, t * t * t);
        pts.push(Pt {
            x: a * p0.x + b * p1.x + c * p2.x + e * p3.x,
            y: a * p0.y + b * p1.y + c * p2.y + e * p3.y,
        });
    }
}

/// Dash cuts the polylines into the "on" pieces of pattern (lengths in
/// points, alternating on and off, starting on; an odd count repeats,
/// as SVG's stroke-dasharray does) and returns them as one path of open
/// subpaths. An empty pattern, or one of zero length, returns the
/// polylines whole. The pattern restarts at each subpath. Polylines that
/// would need more than MaxDashes pieces are returned whole, and cut is
/// true.
pub fn dash(polys: &[Poly], pattern: &[f64]) -> (Path, bool) {
    let mut out = Path::default();
    let mut pattern = pattern.to_vec();
    if pattern.len() % 2 == 1 {
        pattern.extend_from_within(..);
    }
    let mut total = 0.0;
    for v in &pattern {
        total += v;
    }
    let cut = total > 0.0 && length(polys) / total * pattern.len() as f64 > MAX_DASHES as f64;
    if cut {
        pattern.clear();
    }
    for pl in polys {
        let mut pts = pl.pts.clone();
        if pl.closed && !pts.is_empty() {
            pts.push(pts[0]);
        }
        if pattern.is_empty() || !(total > 0.0) {
            for (i, &p) in pts.iter().enumerate() {
                out = if i == 0 {
                    out.move_to(p)
                } else {
                    out.line_to(p)
                };
            }
            continue;
        }
        let (mut idx, mut left, mut on) = (0, pattern[0], true);
        let mut drawing = false;
        for w in pts.windows(2) {
            let (a, b) = (w[0], w[1]);
            let seg = hypot(b.x - a.x, b.y - a.y);
            let mut pos = 0.0;
            while seg - pos > 1e-9 {
                let step = min(left, seg - pos);
                let p0 = lerp_pt(a, b, pos / seg);
                let p1 = lerp_pt(a, b, (pos + step) / seg);
                if on {
                    if !drawing {
                        out = out.move_to(p0);
                        drawing = true;
                    }
                    out = out.line_to(p1);
                }
                pos += step;
                left -= step;
                if left <= 1e-9 {
                    idx = (idx + 1) % pattern.len();
                    (left, on) = (pattern[idx], !on);
                    drawing = false;
                }
            }
        }
    }
    (out, cut)
}

/// length returns the total length of the polylines, closing edges
/// included, leaving out an edge whose length is not a number.
fn length(polys: &[Poly]) -> f64 {
    let mut sum = 0.0;
    for pl in polys {
        for (i, &b) in pl.pts.iter().enumerate() {
            let a = match i {
                0 if pl.closed => pl.pts[pl.pts.len() - 1],
                0 => b,
                _ => pl.pts[i - 1],
            };
            let d = hypot(b.x - a.x, b.y - a.y);
            if !d.is_nan() {
                sum += d;
            }
        }
    }
    sum
}

/// lerpPt returns a + (b-a)*t.
pub(crate) fn lerp_pt(a: Pt, b: Pt, t: f64) -> Pt {
    Pt {
        x: a.x + (b.x - a.x) * t,
        y: a.y + (b.y - a.y) * t,
    }
}
