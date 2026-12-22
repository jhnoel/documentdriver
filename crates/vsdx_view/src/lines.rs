use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// dashPatterns are Visio's LinePattern values 2 to 23 as LibreOffice's
/// import draws them (libvisio VSDContentCollector::_lineProperties):
/// dash and gap lengths as multiples of the line weight.
pub(crate) static DASH_PATTERNS: LazyLock<std::collections::BTreeMap<i64, &'static [f64]>> = LazyLock::new(|| std::collections::BTreeMap::from([
    (2, &[6.0, 3.0][..]),
    (3, &[1.0, 3.0][..]),
    (4, &[6.0, 3.0, 1.0, 3.0][..]),
    (5, &[6.0, 3.0, 1.0, 3.0, 1.0, 3.0][..]),
    (6, &[6.0, 3.0, 6.0, 3.0, 1.0, 3.0][..]),
    (7, &[14.0, 2.0, 6.0, 2.0][..]),
    (8, &[14.0, 2.0, 6.0, 2.0, 6.0, 2.0][..]),
    (9, &[3.0, 2.0][..]),
    (10, &[1.0, 2.0][..]),
    (11, &[3.0, 2.0, 1.0, 2.0][..]),
    (12, &[3.0, 2.0, 1.0, 2.0, 1.0, 2.0][..]),
    (13, &[3.0, 2.0, 3.0, 2.0, 1.0, 2.0][..]),
    (14, &[7.0, 2.0, 3.0, 2.0][..]),
    (15, &[7.0, 2.0, 3.0, 2.0, 3.0, 2.0][..]),
    (16, &[11.0, 5.0][..]),
    (17, &[1.0, 5.0][..]),
    (18, &[11.0, 5.0, 1.0, 5.0][..]),
    (19, &[11.0, 5.0, 1.0, 5.0, 1.0, 5.0][..]),
    (20, &[11.0, 5.0, 11.0, 5.0, 1.0, 5.0][..]),
    (21, &[27.0, 5.0, 11.0, 5.0][..]),
    (22, &[27.0, 5.0, 11.0, 5.0, 11.0, 5.0][..]),
    (23, &[2.0, 2.0][..]),
]));

/// defaultWeight is the line weight drawn when none is derived: 0.75
/// pt, Visio's default line style weight (0.0104 in).
pub(crate) const DEFAULT_WEIGHT: f64 = 0.75;

/// minDashUnit is the smallest weight dash lengths are scaled by, so a
/// hairline's dashes stay visible.
pub(crate) const MIN_DASH_UNIT: f64 = 0.5;

impl View {
    /// strokes draws the outline of the object's paths that are not
    /// NoLine: dashed as its LinePattern, with arrowheads on a connector's
    /// or an open path's ends.
    pub(crate) fn strokes(&mut self, ob: &vsdx_model::Object, d: &vsdx_model::Drawing) {
        todo!()
    }
}

/// reversed returns pts in reverse order, in a new slice.
pub(crate) fn reversed(pts: &[geom::Pt]) -> Vec<geom::Pt> {
    todo!()
}

/// arrow is an arrowhead to draw: its index as stored, the marker
/// outline in a 20 by 20 box with the tip at (10, 0) and the base at
/// y 20 (libvisio's marker paths for 4 and 5; a circle of our own for
/// 10), and its length in points.
#[derive(Clone, Debug, Default, PartialEq)]
pub(crate) struct Arrow {
    pub(crate) index: String,
    pub(crate) length: f64,
    pub(crate) shape: Vec<geom::Pt>,
    /// centred is set when the box's centre, not its tip, sits on the
    /// line's end point (the dot).
    pub(crate) centred: bool,
    /// back is how far behind the tip the line stops, as a fraction of
    /// the length, so it ends inside the head.
    pub(crate) back: f64,
    /// fallback is set when the arrow has no outline of its own and is
    /// drawn as the triangle.
    pub(crate) fallback: bool,
}

impl View {
    /// noteFallback notes an arrowhead about to be drawn as the triangle
    /// because its arrow has no outline of its own.
    pub(crate) fn note_fallback(&mut self, a: &Arrow) {
        todo!()
    }
}

/// arrowOf returns the arrowhead of a line end of weight w, nil for
/// none. Its width is LibreOffice's for the weight (libvisio:
/// 0.1/(w*w+1) + 2.54w inches for a weight of w inches, at least
/// 0.05 in) and its length equals its width, as both markers' boxes
/// are square. Only triangle, stealth and dot have outlines; any other
/// arrow gets the triangle's, with fallback set. The dot is libvisio's
/// marker 10, a filled circle centred on the end at 0.7 of the width;
/// the line is not shortened and runs to its centre.
pub(crate) fn arrow_of(e: Option<&vsdx_model::LineEnd>, w: f64) -> Option<Arrow> {
    todo!()
}

impl Arrow {
    /// place puts the arrowhead at the end of pts (its last point is the
    /// tip), aimed along the path over the head's length, and returns the
    /// path shortened so the line stops inside the head, with the head's
    /// fill item.
    pub(crate) fn place(&self, pts: &[geom::Pt], color: &str) -> (Vec<geom::Pt>, render::Item) {
        todo!()
    }

    /// outline returns the arrowhead's outline at the end of pts: its tip
    /// on the last point, or its centre there for a centred head, aimed
    /// along the path over the head's length.
    pub(crate) fn outline(&self, pts: &[geom::Pt]) -> Vec<geom::Pt> {
        todo!()
    }
}

/// pointBack returns the point d back from the end of pts along it and
/// pts cut there (at least two points). A path shorter than d returns
/// its start and its first point twice.
pub(crate) fn point_back(pts: &[geom::Pt], d: f64) -> (geom::Pt, Vec<geom::Pt>) {
    todo!()
}

impl View {
    /// picture draws a picture's image in its box, cropped as read shows.
    pub(crate) fn picture(&mut self, ob: &vsdx_model::Object) {
        todo!()
    }

    /// text lays out a text block and draws it, over its text background
    /// when info (the object's text block cells) shows a colour.
    pub(crate) fn text(&mut self, tb: &vsdx_model::TextBlock, info: Option<&vsdx_model::TextBlockInfo>) {
        todo!()
    }
}
