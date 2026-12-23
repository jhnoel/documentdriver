use crate::*;

/// Pt is a point. Coordinates are in EMU unless stated otherwise.
pub type Pt = geom::Pt;

/// Affine is a 2D affine map in the SVG matrix convention (geom.Affine);
/// the y axis points down, so a positive rotation is clockwise on screen,
/// as in DrawingML.
pub type Affine = geom::Affine;

/// Identity is the identity map.
pub fn identity() -> geom::Affine {
    geom::identity()
}

/// Xfrm is a DrawingML transform (a:xfrm): offset and extent in EMU,
/// rotation in degrees clockwise, and flips, as a geom.Box; its Matrix
/// maps the shape's local coordinates to its parent's coordinate space.
pub type Xfrm = geom::GeomBox;

/// GroupXfrm is a group's transform: its own Xfrm plus the child
/// coordinate space (a:chOff, a:chExt) that is mapped onto it.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct GroupXfrm {
    pub xfrm: geom::GeomBox,
    pub ch_x: f64,
    pub ch_y: f64,
    pub ch_w: f64,
    pub ch_h: f64,
}

gostd::sentinel! {
    /// ErrDegenerateGroup is returned when a group's child extent is zero while
    /// its extent is not, so the child-to-group scale is undefined.
    pub fn err_degenerate_group = "group child extent is zero but its extent is not"
}

impl GroupXfrm {
    /// ChildMatrix maps the group's child coordinate space to the group's
    /// parent space: chOff/chExt onto off/ext, then the group's flips and
    /// rotation about its centre. A zero child extent with a zero extent scales
    /// by 1 on that axis, which is what an empty group frame implies.
    pub fn child_matrix(self) -> std::result::Result<geom::Affine, gostd::Error> {
        let sx = axis_scale(self.xfrm.w, self.ch_w)?;
        let sy = axis_scale(self.xfrm.h, self.ch_h)?;
        let to_local = geom::translate(-self.ch_x, -self.ch_y).then(geom::scale(sx, sy));
        Ok(to_local.then(self.xfrm.matrix()))
    }
}

/// axisScale returns the scale factor from child to extent, erroring on degenerate extents.
pub(crate) fn axis_scale(ext: f64, ch: f64) -> std::result::Result<f64, gostd::Error> {
    if ch == 0.0 {
        return if ext == 0.0 {
            Ok(1.0)
        } else {
            Err(err_degenerate_group())
        };
    }
    Ok(ext / ch)
}

/// Placed is an object's transform resolved into slide space.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Placed {
    /// Box is the unrotated box in slide space whose centre is the
    /// object's centre: rotation and flips apply about that centre.
    pub box_: geom::GeomBox,
    /// M maps the object's local coordinates (0..w, 0..h of its stored
    /// extent) to slide space.
    pub m: geom::Affine,
    /// Skew is how far, in degrees, the mapped axes are from perpendicular
    /// when that is within SkewTolerance; Box is then the rectangle that
    /// keeps the mapped x axis. Zero for an exact rectangle.
    pub skew: f64,
}

/// ErrSkew is returned when an object's image under its groups is not a
/// rectangle (a rotated child under a non-uniformly scaled group), so it
/// has no faithful box, rotation and flips.
pub fn err_skew() -> gostd::Error {
    geom::err_skew()
}

/// SkewTolerance is the largest corner displacement, in EMU, between an
/// object's true image under its groups and the rectangle reported for it.
/// PowerPoint stores group extents as whole EMU, so nested rotated groups
/// carry slightly non-uniform scales: in the corpus these give skews of
/// 4e-6 to 0.045 degrees (corner displacement well under 0.5 pt), while
/// genuinely skewed children are 2.7 degrees and more. Half a point
/// separates the two and matches GlueTolerance.
pub const SKEW_TOLERANCE: f64 = 6350.0;

/// Parent is the map from a group's child space to slide space, with the
/// parity of the flips applied on the way. The slide itself is Root.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Parent {
    pub m: geom::Affine,
    pub flip_h: bool,
    pub flip_v: bool,
}

/// Root is the slide's own coordinate space.
pub fn root() -> Parent {
    Parent {
        m: identity(),
        flip_h: false,
        flip_v: false,
    }
}

impl Parent {
    /// Child returns the parent map for the children of group g placed under p.
    pub fn child(self, g: GroupXfrm) -> std::result::Result<Parent, gostd::Error> {
        let m = g.child_matrix()?;
        Ok(Parent {
            m: m.then(self.m),
            flip_h: self.flip_h != g.xfrm.flip_h,
            flip_v: self.flip_v != g.xfrm.flip_v,
        })
    }
}

/// Place resolves an object with local transform x under parent p. The
/// slide-space flips are the parity of the object's and its groups' flips
/// on each axis; the rotation is then unique. It fails with ErrNotFinite
/// when the numbers of the groups overflow.
pub fn place(x: geom::GeomBox, p: Parent) -> std::result::Result<Placed, gostd::Error> {
    let m = x.matrix().then(p.m);
    let (box_, skew) = geom::decompose(m, x.w, x.h, x.flip_v != p.flip_v, SKEW_TOLERANCE)?;
    if !finite_box(&m, &box_) {
        return Err(err_not_finite());
    }
    Ok(Placed { box_, m, skew })
}

gostd::sentinel! {
    /// ErrInexpressible is returned by Unplace when the requested slide-space
    /// transform cannot be written in the group's child space with DrawingML's
    /// box, rotation and flips.
    pub fn err_inexpressible = "transform not expressible in the group's coordinate space"
}

/// Unplace inverts Place: given the slide-space transform want (as Place
/// reports it) and the parent map, it returns the local Xfrm to store. It
/// fails with ErrInexpressible when the result would need skew, which
/// happens for a rotated object under a non-uniformly scaled rotated
/// group, and when the parent map is singular.
pub fn unplace(want: geom::GeomBox, p: Parent) -> std::result::Result<geom::GeomBox, gostd::Error> {
    let Some(inv) = p.m.invert() else {
        return Err(err_inexpressible());
    };
    let m = want.matrix().then(inv);
    // m maps want's local box (0..W, 0..H) into child space. The stored
    // local box has extent (w, h) with m = Matrix(local) * diag(w/W, h/H)
    // in local coordinates, so decompose with the requested extent.
    let (x, _) = geom::decompose(m, want.w, want.h, want.flip_v != p.flip_v, SKEW_TOLERANCE)
        .map_err(|_| err_inexpressible())?;
    // Decompose measured any skew in the child space, whose units the
    // group's scale distorts; measure it where it is shown, in slide space.
    place(x, p).map_err(|_| err_inexpressible())?;
    Ok(x)
}
