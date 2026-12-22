use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Unplace inverts Box: given the view box want (points, y down, as Box
/// reports it) of a shape in frame f on a page pageHeight inches high,
/// and the shape's LocPin as fractions of its size (locX = LocPinX/Width;
/// 0.5 for a new shape), it returns the transform to store (inches,
/// radians, flips relative to the frame's). It fails with
/// geom.ErrSkew when the frame cannot hold the box without skew. Chunk K1.
///
/// The box's own map (want.Matrix, box-local points to view points) is
/// carried back through the view and the frame to frame inches, and
/// decomposed there: the decomposed box is the shape in its parent
/// space. That decomposition's vertical flip is the complement of the
/// stored FlipY, because a box's local y runs down the view while a
/// shape's local y runs up (see Box), and its horizontal flip, rotation
/// (in degrees in the frame's y-up space, normalised by Decompose to
/// [0, 360)) and size are the stored ones; the stored angle is that
/// rotation in radians, wrapped to (-pi, pi] as Visio's ATAN2 yields
/// it. The pin is where the LocPin point (locX, 1-locY of the box, the
/// y turned round for the same reason) lands in the frame. Skew is
/// measured in frame inches converted to points along the frame's x
/// axis, and then again where the box is shown, in view points, as
/// derive.Unplace does in pptx: the frame's scale distorts the first
/// measure.
pub fn unplace(f: Frame, want: geom::GeomBox, page_height: f64, loc_x: f64, loc_y: f64) -> std::result::Result<Transform, gostd::Error> {
    todo!()
}
