use crate::*;
use gostd::math::{max, min};

/// maxDrawingSegments and maxDrawingWork bound what the patterns of one
/// drawing cost together, whatever the number of its shapes: the path
/// segments of its dashes, dots and hatch lines, and the edge tests that
/// place them.
const MAX_DRAWING_SEGMENTS: usize = 2_000_000;
const MAX_DRAWING_WORK: f64 = 500_000_000.0;

/// Budget counts what the patterns of one drawing have cost so far. The
/// default value is a drawing with none.
#[derive(Clone, Copy, Debug, Default)]
pub struct Budget {
    segments: usize,
    work: f64,
}

impl Budget {
    /// Spent reports whether the drawing has no room for another pattern.
    /// The pattern that reaches a bound is still drawn whole.
    pub fn spent(&self) -> bool {
        self.segments >= MAX_DRAWING_SEGMENTS || self.work >= MAX_DRAWING_WORK
    }

    /// Drew counts the segments of a pattern's path.
    pub fn drew(&mut self, p: &Path) {
        self.segments += p.0.len();
    }

    /// Filled counts the work of filling area with a pattern whose marks
    /// are spacing apart: every edge tested once for each grid cell of the
    /// area's box for dots, and once for each line for a hatch.
    pub fn filled(&mut self, area: &[Poly], spacing: f64, dots: bool) {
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
        let edges = area.iter().map(|pl| pl.pts.len()).sum::<usize>() as f64;
        let (w, h) = ((x1 - x0) / spacing + 1.0, (y1 - y0) / spacing + 1.0);
        let work = if dots { w * h * edges } else { (w + h) * edges };
        if work > 0.0 {
            self.work += min(work, MAX_HATCH_WORK);
        }
    }
}
