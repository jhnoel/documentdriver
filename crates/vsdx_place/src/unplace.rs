use crate::*;
use geom::{GeomBox, Pt, err_skew};
use std::f64::consts::PI;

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
pub fn unplace(
    f: Frame,
    want: GeomBox,
    page_height: f64,
    loc_x: f64,
    loc_y: f64,
) -> gostd::Result<Transform> {
    if ![
        want.x,
        want.y,
        want.w,
        want.h,
        want.rot,
        page_height,
        loc_x,
        loc_y,
    ]
    .iter()
    .all(|v| v.is_finite())
        || want.w < 0.0
        || want.h < 0.0
    {
        return Err(err_skew());
    }
    let view = view(page_height);
    let view_inv = view.invert().ok_or_else(err_skew)?;
    let frame_inv = f.m.invert().ok_or_else(err_skew)?;
    let m = want.matrix().then(view_inv).then(frame_inv);
    let x_axis = f.m.then(view).vec(Pt { x: 1.0, y: 0.0 });
    let scale = gostd::math::hypot(x_axis.x, x_axis.y);
    if scale == 0.0 {
        return Err(err_skew());
    }
    let (in_frame, _) = geom::decompose(
        m,
        want.w,
        want.h,
        want.flip_v == f.flip_y,
        SKEW_TOLERANCE / scale,
    )?;
    let pin = m.apply(Pt {
        x: loc_x * want.w,
        y: (1.0 - loc_y) * want.h,
    });
    let mut angle = in_frame.rot * PI / 180.0;
    if angle > PI {
        angle -= 2.0 * PI;
    }
    let t = Transform {
        pin_x: pin.x,
        pin_y: pin.y,
        width: in_frame.w,
        height: in_frame.h,
        loc_pin_x: loc_x * in_frame.w,
        loc_pin_y: loc_y * in_frame.h,
        angle,
        flip_x: in_frame.flip_h,
        flip_y: !in_frame.flip_v,
    };
    if t.width != 0.0 && t.height != 0.0 {
        let shown = in_frame.matrix().then(f.m).then(view);
        geom::decompose(shown, t.width, t.height, want.flip_v, SKEW_TOLERANCE)?;
    }
    Ok(t)
}
