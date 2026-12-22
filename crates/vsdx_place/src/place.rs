use geom::{Affine, GeomBox, Pt};

/// SkewTolerance is the largest corner displacement, in points, between
/// a shape's true image under its groups and the box reported for it;
/// half a point, as pptx (derive.SkewTolerance) and GlueTolerance.
pub const SKEW_TOLERANCE: f64 = 0.5;

/// GlueTolerance is how far, in points, a glued end may sit from its
/// site before read reports stale-connector (as pptx).
pub const GLUE_TOLERANCE: f64 = 0.5;

/// Transform is a shape's effective transform cells in stored units
/// (inches, radians).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Transform {
    pub pin_x: f64,
    pub pin_y: f64,
    pub width: f64,
    pub height: f64,
    pub loc_pin_x: f64,
    pub loc_pin_y: f64,
    pub angle: f64,
    pub flip_x: bool,
    pub flip_y: bool,
}

impl Transform {
    /// Local returns the map from the shape's local space (inches, y up,
    /// 0..Width x 0..Height) to its parent's space (inches, y up). Chunk P1.
    pub fn local(&self) -> Affine {
        let fx = if self.flip_x { -1.0 } else { 1.0 };
        let fy = if self.flip_y { -1.0 } else { 1.0 };
        // vsdx_vsd::degrees returns the negated angle (the view's clockwise
        // degrees), so negating it again gives the counter-clockwise angle
        // in degrees that geom::rotate lays out in a y-up space.
        geom::translate(-self.loc_pin_x, -self.loc_pin_y)
            .then(geom::scale(fx, fy))
            .then(geom::rotate(-vsdx_vsd::degrees(self.angle)))
            .then(geom::translate(self.pin_x, self.pin_y))
    }
}

/// Frame is a parent space placed in the page: the map from it to page
/// space (inches, y up), and the parity of the flips on the way.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Frame {
    pub m: geom::Affine,
    pub flip_x: bool,
    pub flip_y: bool,
}

/// Page is the page's own space.
pub fn page() -> Frame {
    Frame {
        m: geom::identity(),
        flip_x: false,
        flip_y: false,
    }
}

impl Frame {
    /// Child returns the frame of the children of group g placed in f.
    /// Chunk P1.
    pub fn child(self, g: &Transform) -> Frame {
        Frame {
            m: g.local().then(self.m),
            flip_x: self.flip_x != g.flip_x,
            flip_y: self.flip_y != g.flip_y,
        }
    }
}

/// View is the frame of the view: page inches, y up, to points, y down,
/// for a page pageHeight inches high: (x, y) -> (72x, 72(pageHeight-y)).
/// Chunk P1.
pub fn view(page_height: f64) -> Affine {
    geom::scale(72.0, -72.0).then(geom::translate(0.0, 72.0 * page_height))
}

/// Box returns the view box of a shape with transform t in frame f on a
/// page pageHeight inches high: lengths in points, rotation in degrees
/// clockwise, the flips the parity of the shape's and its groups'.
/// It fails with geom.ErrSkew past SkewTolerance. Chunk P1.
pub fn box_(f: Frame, t: &Transform, page_height: f64) -> gostd::Result<GeomBox> {
    // geom::decompose reads a box in view-oriented local coordinates
    // (y down), while a shape's local space is y up: its corner (x, y)
    // is the shape's (x, Height-y). Compose that turn with the shape's
    // own map to the view so the decomposition's flips are the stored
    // flips' parity and its rotation is degrees clockwise.
    let turn = geom::scale(1.0, -1.0).then(geom::translate(0.0, t.height));
    let m = turn.then(t.local()).then(f.m).then(view(page_height));
    let (shown, _) = geom::decompose(m, t.width, t.height, t.flip_y != f.flip_y, SKEW_TOLERANCE)?;
    Ok(shown)
}

/// Point returns where a point of f's space (inches, y up; a 1-D shape's
/// BeginX, BeginY are in its parent's space) is in the view (points, y
/// down). Chunk P1.
pub fn point(f: Frame, x: f64, y: f64, page_height: f64) -> Pt {
    f.m.then(view(page_height)).apply(Pt { x, y })
}

/// Site returns where a point of the shape's local space (a Connection
/// row's X, Y) is in the view. Chunk P1.
pub fn site(f: Frame, t: &Transform, x: f64, y: f64, page_height: f64) -> Pt {
    t.local()
        .then(f.m)
        .then(view(page_height))
        .apply(Pt { x, y })
}
