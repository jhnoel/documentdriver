use crate::*;
use geom::Pt;
use gostd::math::{max, min, to_int};

/// MaxHatchMarks bounds the lines or dots one hatched area draws; an
/// area that would need more is drawn with this many, and Hatch reports
/// that it was cut. maxHatchWork bounds the line-edge tests (Hatch) and
/// grid cells (Dots) one area costs, so a huge or many-edged area is
/// cut rather than slow.
pub const MAX_HATCH_MARKS: i64 = 20000;

pub(crate) const MAX_HATCH_WORK: f64 = 100_000_000.0;

/// maxHatchPieces bounds the pieces Hatch cuts its lines into, for an
/// outline that crosses each line many times.
const MAX_HATCH_PIECES: usize = 200_000;

/// Hatch returns the parallel lines of a hatch clipped to area (closed
/// polylines, non-zero winding): lines at angle degrees (clockwise from
/// the x axis, y down), spacing apart, through the page origin so that
/// neighbouring areas line up, as a path of open two-point subpaths.
/// cut is true when MaxHatchMarks or maxHatchPieces stopped it, or lines
/// too far from the origin to be told apart.
pub fn hatch(area: &[Poly], angle: f64, spacing: f64) -> (Path, bool) {
    let mut p = Path::default();
    if !(spacing > 0.0) || area.is_empty() {
        return (p, false);
    }
    let (s, c) = geom::sin_cos_deg(angle);
    let d = Pt { x: c, y: s }; // along the lines
    let n = Pt { x: -s, y: c }; // across them
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for pt in area.iter().flat_map(|pl| &pl.pts) {
        let v = pt.x * n.x + pt.y * n.y;
        (lo, hi) = (min(lo, v), max(hi, v));
    }
    if lo.is_infinite() || lo.is_nan() || hi.is_nan() {
        return (p, false);
    }
    let edges: usize = area.iter().map(|pl| pl.pts.len()).sum();
    let (first, mut last) = ((lo / spacing).ceil(), (hi / spacing).floor());
    let mut limit = MAX_HATCH_MARKS as f64;
    if edges > 0 {
        limit = min(limit, (MAX_HATCH_WORK / edges as f64).floor());
    }
    let mut cut = false;
    if last - first + 1.0 > limit {
        (last, cut) = (first + limit - 1.0, true);
    }
    // Where a line crosses an edge, and the edge's winding.
    let mut xs: Vec<(f64, i64)> = Vec::new();
    let mut next = first;
    while next <= last {
        if p.0.len() >= 2 * MAX_HATCH_PIECES {
            return (p, true);
        }
        let k = next;
        next = k + 1.0;
        if next == k {
            // k is too large to count up from.
            return (p, true);
        }
        let off = k * spacing;
        if off - lo < 1e-9 || hi - off < 1e-9 {
            continue; // a line along the outline's extreme edge
        }
        xs.clear();
        for pl in area {
            let m = pl.pts.len();
            for i in 0..m {
                let (a, b) = (pl.pts[i], pl.pts[(i + 1) % m]);
                let (va, vb) = (a.x * n.x + a.y * n.y - off, b.x * n.x + b.y * n.y - off);
                // Half-open rule: an edge counts when it crosses from
                // one side to the other, a vertex on the line counted
                // once.
                if (va < 0.0) == (vb < 0.0) {
                    continue;
                }
                let f = va / (va - vb);
                let pt = lerp_pt(a, b, f);
                xs.push((pt.x * d.x + pt.y * d.y, if vb < va { -1 } else { 1 }));
            }
        }
        sort::sort_func(&mut xs, |a, b| a.0 < b.0);
        let (mut wind, mut t0) = (0, 0.0);
        let base = Pt {
            x: n.x * off,
            y: n.y * off,
        };
        for &(t, w) in &xs {
            let before = wind;
            wind += w;
            if before == 0 && wind != 0 {
                t0 = t;
            } else if before != 0 && wind == 0 && t - t0 > 1e-9 {
                p = p.move_to(Pt {
                    x: base.x + d.x * t0,
                    y: base.y + d.y * t0,
                });
                p = p.line_to(Pt {
                    x: base.x + d.x * t,
                    y: base.y + d.y * t,
                });
            }
        }
    }
    (p, cut)
}

/// Inside reports whether pt is inside area (closed polylines,
/// non-zero winding).
pub fn inside(area: &[Poly], pt: Pt) -> bool {
    let mut wind = 0;
    for pl in area {
        let m = pl.pts.len();
        for i in 0..m {
            let (a, b) = (pl.pts[i], pl.pts[(i + 1) % m]);
            if (a.y <= pt.y) == (b.y <= pt.y) {
                continue;
            }
            let x = a.x + (pt.y - a.y) / (b.y - a.y) * (b.x - a.x);
            if x > pt.x {
                wind += if b.y > a.y { 1 } else { -1 };
            }
        }
    }
    wind != 0
}

/// Dots returns square dots of side size on a grid spacing apart
/// (aligned to the page origin, alternate rows offset by half a
/// spacing) whose centres are inside area, as one fill path. cut is
/// true when MaxHatchMarks stopped it.
pub fn dots(area: &[Poly], spacing: f64, size: f64) -> (Path, bool) {
    let mut p = Path::default();
    if !(spacing > 0.0) || !(size > 0.0) {
        return (p, false);
    }
    let (mut x0, mut y0, mut x1, mut y1) = (
        f64::INFINITY,
        f64::INFINITY,
        f64::NEG_INFINITY,
        f64::NEG_INFINITY,
    );
    for pt in area.iter().flat_map(|pl| &pl.pts) {
        (x0, y0) = (min(x0, pt.x), min(y0, pt.y));
        (x1, y1) = (max(x1, pt.x), max(y1, pt.y));
    }
    if x0.is_infinite() || (x0 + y0 + x1 + y1).is_nan() {
        return (p, false);
    }
    let edges: usize = area.iter().map(|pl| pl.pts.len()).sum();
    // An area without height still has columns to count, and the reverse.
    let most = MAX_HATCH_WORK / edges.max(1) as f64;
    if (x1 - x0) / spacing * (y1 - y0) / spacing > most || max(x1 - x0, y1 - y0) / spacing > most {
        return (p, true);
    }
    let (mut count, h) = (0, size / 2.0);
    let mut j = (y0 / spacing).floor();
    while j * spacing <= y1 {
        let row = count;
        let shift = if to_int(j) % 2 != 0 {
            spacing / 2.0
        } else {
            0.0
        };
        let mut i = (x0 / spacing).floor() - 1.0;
        while i * spacing + shift <= x1 {
            let c = Pt {
                x: i * spacing + shift,
                y: j * spacing,
            };
            if !(c.x < x0) && inside(area, c) {
                if count == MAX_HATCH_MARKS {
                    return (p, true);
                }
                count += 1;
                p.0.extend(
                    polygon(&[
                        Pt {
                            x: c.x - h,
                            y: c.y - h,
                        },
                        Pt {
                            x: c.x + h,
                            y: c.y - h,
                        },
                        Pt {
                            x: c.x + h,
                            y: c.y + h,
                        },
                        Pt {
                            x: c.x - h,
                            y: c.y + h,
                        },
                    ])
                    .0,
                );
            } else if i + 1.0 == i {
                // i is too large to count up from.
                return (p, true);
            }
            i += 1.0;
        }
        if j + 1.0 == j && count == row {
            // j is too large to count up from.
            return (p, true);
        }
        j += 1.0;
    }
    (p, false)
}
