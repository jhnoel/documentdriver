use crate::*;
use geom::{Affine, GeomBox, Pt};
use gostd::math::{atan2, cos, hypot, sin};
use std::f64::consts::PI;

/// pointsPerInch converts the shape sheet's inches to view points.
pub(crate) const POINTS_PER_INCH: f64 = 72.0;

/// TextCells are a shape's text transform cells in its local inches
/// (TxtWidth, TxtHeight, TxtPinX, TxtPinY, TxtLocPinX, TxtLocPinY) and
/// TxtAngle in radians.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct TextCells {
    pub w: f64,
    pub h: f64,
    pub pin_x: f64,
    pub pin_y: f64,
    pub loc_pin_x: f64,
    pub loc_pin_y: f64,
    pub angle: f64,
}

/// DefaultText returns the text cells Visio's default formulas give a
/// shape of transform t: the block is the shape's box, pinned at its
/// centre, at no angle.
pub fn default_text(t: &Transform) -> TextCells {
    TextCells {
        w: t.width,
        h: t.height,
        pin_x: t.width / 2.0,
        pin_y: t.height / 2.0,
        loc_pin_x: t.width / 2.0,
        loc_pin_y: t.height / 2.0,
        angle: 0.0,
    }
}

/// TextFrame returns the map from a text block's own space (points, y
/// down, origin at its top-left corner) to the view, and the block's
/// width and height in points, for cells c of a shape of transform t in
/// frame f on a page pageHeight inches high. A flipped shape does not
/// mirror its text, so a frame that would is reflected about the
/// block's vertical centre line.
pub fn text_frame(c: TextCells, t: &Transform, f: Frame, page_height: f64) -> (Affine, f64, f64) {
    let (w, h) = (c.w * POINTS_PER_INCH, c.h * POINTS_PER_INCH);
    let to_block =
        geom::scale(1.0 / POINTS_PER_INCH, -1.0 / POINTS_PER_INCH).then(geom::translate(0.0, c.h));
    let local = geom::translate(-c.loc_pin_x, -c.loc_pin_y)
        .then(geom::rotate(c.angle * 180.0 / PI))
        .then(geom::translate(c.pin_x, c.pin_y));
    let mut frame = to_block
        .then(local)
        .then(t.local())
        .then(f.m)
        .then(view(page_height));
    if frame.a * frame.d - frame.b * frame.c < 0.0 {
        frame = geom::scale(-1.0, 1.0)
            .then(geom::translate(w, 0.0))
            .then(frame);
    }
    (frame, w, h)
}

/// TextBox returns the text block's place on the page as read shows it
/// (TextFrame): its rectangle before rotation, centred where the
/// block's centre lands, its size through the frame, and Rot the angle
/// of its baseline on the page, as an object's rot is measured.
pub fn text_box(c: TextCells, t: &Transform, f: Frame, page_height: f64) -> GeomBox {
    let (frame, w, h) = text_frame(c, t, f, page_height);
    let ctr = frame.apply(Pt {
        x: w / 2.0,
        y: h / 2.0,
    });
    let pw = hypot(frame.a, frame.b) * w;
    let ph = hypot(frame.c, frame.d) * h;
    GeomBox {
        x: ctr.x - pw / 2.0,
        y: ctr.y - ph / 2.0,
        w: pw,
        h: ph,
        rot: geom::norm_deg(atan2(frame.b, frame.a) * 180.0 / PI),
        ..Default::default()
    }
}

gostd::sentinel! {
    /// ErrTextBox reports a text box that cannot be placed: a shape whose
    /// transform has no inverse, or a size that is not positive and finite.
    pub fn err_text_box = "place: the text box cannot be placed on this shape"
}

/// TextCellsFor returns the cells that put a shape's text block at box
/// b on the page (TextBox's form: the rectangle before rotation, Rot
/// the baseline's angle in degrees), pinned at its centre: the inverse
/// of TextBox, so TextBox(TextCellsFor(b)) is b.
pub fn text_cells_for(
    b: GeomBox,
    t: &Transform,
    f: Frame,
    page_height: f64,
) -> gostd::Result<TextCells> {
    let m = t.local().then(f.m).then(view(page_height));
    let det = m.a * m.d - m.b * m.c;
    // A NaN fails each of these, as in Go's negated comparisons.
    let placeable =
        det.abs() > 1e-12 && b.w > 0.0 && b.h > 0.0 && b.w != f64::INFINITY && b.h != f64::INFINITY;
    if !placeable {
        return Err(err_text_box());
    }
    let inv = m.invert().ok_or_else(err_text_box)?;
    let pin = inv.apply(Pt {
        x: b.x + b.w / 2.0,
        y: b.y + b.h / 2.0,
    });
    // The baseline's direction on the page; a block the frame would
    // mirror is reflected (text_frame), so its x axis runs the other
    // way through m.
    let rad = b.rot * PI / 180.0;
    let mut d = Pt {
        x: cos(rad),
        y: sin(rad),
    };
    if det > 0.0 {
        d = Pt { x: -d.x, y: -d.y };
    }
    let v = inv.vec(d);
    let mut angle = atan2(v.y, v.x);
    if angle.abs() < 1e-12 {
        angle = 0.0;
    }
    // Lengths: the page size of one local inch along the block's axes.
    let ax = m.vec(Pt {
        x: cos(angle),
        y: sin(angle),
    });
    let ay = m.vec(Pt {
        x: -sin(angle),
        y: cos(angle),
    });
    let (sx, sy) = (hypot(ax.x, ax.y), hypot(ay.x, ay.y));
    let (w, h) = (b.w / sx, b.h / sy);
    Ok(TextCells {
        w,
        h,
        pin_x: pin.x,
        pin_y: pin.y,
        loc_pin_x: w / 2.0,
        loc_pin_y: h / 2.0,
        angle,
    })
}
