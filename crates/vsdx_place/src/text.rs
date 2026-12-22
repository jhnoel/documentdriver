use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// pointsPerInch converts the shape sheet's inches to view points.
pub(crate) const POINTS_PER_INCH: i64 = 72;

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
    todo!()
}

/// TextFrame returns the map from a text block's own space (points, y
/// down, origin at its top-left corner) to the view, and the block's
/// width and height in points, for cells c of a shape of transform t in
/// frame f on a page pageHeight inches high. A flipped shape does not
/// mirror its text, so a frame that would is reflected about the
/// block's vertical centre line.
pub fn text_frame(c: TextCells, t: &Transform, f: Frame, page_height: f64) -> (geom::Affine, f64, f64) {
    todo!()
}

/// TextBox returns the text block's place on the page as read shows it
/// (TextFrame): its rectangle before rotation, centred where the
/// block's centre lands, its size through the frame, and Rot the angle
/// of its baseline on the page, as an object's rot is measured.
pub fn text_box(c: TextCells, t: &Transform, f: Frame, page_height: f64) -> geom::GeomBox {
    todo!()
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
pub fn text_cells_for(b: geom::GeomBox, t: &Transform, f: Frame, page_height: f64) -> std::result::Result<TextCells, gostd::Error> {
    todo!()
}
