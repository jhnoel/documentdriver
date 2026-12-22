use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// MaxHatchMarks bounds the lines or dots one hatched area draws; an
/// area that would need more is drawn with this many, and Hatch reports
/// that it was cut. maxHatchWork bounds the line-edge tests (Hatch) and
/// grid cells (Dots) one area costs, so a huge or many-edged area is
/// cut rather than slow.
pub const MAX_HATCH_MARKS: i64 = 20000;

pub(crate) const MAX_HATCH_WORK: i64 = 100000000;

/// Hatch returns the parallel lines of a hatch clipped to area (closed
/// polylines, non-zero winding): lines at angle degrees (clockwise from
/// the x axis, y down), spacing apart, through the page origin so that
/// neighbouring areas line up, as a path of open two-point subpaths.
/// cut is true when MaxHatchMarks stopped it.
pub fn hatch(area: &[Poly], angle: f64, spacing: f64) -> (Path, bool) {
    todo!()
}

/// Inside reports whether pt is inside area (closed polylines,
/// non-zero winding).
pub fn inside(area: &[Poly], pt: geom::Pt) -> bool {
    todo!()
}

/// Dots returns square dots of side size on a grid spacing apart
/// (aligned to the page origin, alternate rows offset by half a
/// spacing) whose centres are inside area, as one fill path. cut is
/// true when MaxHatchMarks stopped it.
pub fn dots(area: &[Poly], spacing: f64, size: f64) -> (Path, bool) {
    todo!()
}
