use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Pt is a point. The unit is the caller's.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

/// Affine is a 2D affine map in the SVG matrix(a b c d e f) convention:
///
///     x' = A*x + C*y + E
///     y' = B*x + D*y + F
///
/// The y axis points down, so a positive rotation is clockwise on screen,
/// as in DrawingML.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Affine {
    pub a: f64,
    pub b: f64,
    pub c: f64,
    pub d: f64,
    pub e: f64,
    pub f: f64,
}

/// Identity is the identity map.
// PORT: the Go variable Identity (geom.go:30); use a LazyLock or thread_local if building it per call costs.
pub fn identity() -> Affine {
    todo!()
}

impl Affine {
    /// Apply maps p.
    pub fn apply(self, p: Pt) -> Pt {
        todo!()
    }

    /// Vec maps the vector v (no translation).
    pub fn vec(self, v: Pt) -> Pt {
        todo!()
    }

    /// Then returns the map that applies m, then n.
    pub fn then(self, n: Affine) -> Affine {
        todo!()
    }

    /// Invert returns the inverse map, and false if m is singular.
    pub fn invert(self) -> Option<Affine> {
        todo!()
    }
}

/// Translate returns a translation affine map.
pub fn translate(x: f64, y: f64) -> Affine {
    todo!()
}

/// Scale returns a scaling affine map.
pub fn scale(x: f64, y: f64) -> Affine {
    todo!()
}

/// Rotate returns a rotation affine map in degrees, clockwise on screen.
pub fn rotate(deg: f64) -> Affine {
    todo!()
}

/// SinCosDeg returns the sine and cosine of deg degrees, exact at
/// multiples of 90 degrees, so that right-angle rotations introduce no
/// rounding.
pub fn sin_cos_deg(deg: f64) -> (f64, f64) {
    todo!()
}

/// NormDeg normalises an angle to [0, 360), snapping values within 1e-9 of
/// a whole degree count so right angles stay exact.
pub fn norm_deg(d: f64) -> f64 {
    todo!()
}

/// FormatNum formats a number with at most two decimals, trimming zeros.
/// It is the one formatting rule of the views' lengths and of the codecs
/// that write them, so a value shown can be compared with a value written
/// in the same form.
pub fn format_num(f: f64) -> String {
    todo!()
}

/// Box is an object's frame as the views show it: the unrotated box (left,
/// top, width, height), the rotation in degrees clockwise about the box
/// centre, and the flips, applied first, about that centre.
///
/// (Go: `Box`)
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct GeomBox {
    pub x: f64,
    pub y: f64,
    pub w: f64,
    pub h: f64,
    pub rot: f64,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl GeomBox {
    /// Matrix maps the box's local coordinates (0..W, 0..H, before flips and
    /// rotation) to the space the box is in. Flips and rotation are about the
    /// box centre: flips first, then rotation.
    pub fn matrix(self) -> Affine {
        todo!()
    }
}

gostd::sentinel! {
    /// ErrSkew is returned when an object's image under its groups is not a
    /// rectangle (a rotated child under a non-uniformly scaled group), so it
    /// has no faithful box, rotation and flips.
    pub fn err_skew = "transform is not expressible as box, rotation and flips (skew)"
}

/// Decompose writes the map m of a w x h local box as a box, rotation and
/// flips in m's target space. flipV is the wanted vertical flip; flipH
/// follows from the sign of the determinant (an odd number of reflections
/// means exactly one flip). With both fixed the rotation is unique. It
/// also returns how far, in degrees, the mapped axes are from
/// perpendicular; when the far corner of the box moves by more than tol
/// (in the target space's unit) because of that, it fails with ErrSkew.
pub fn decompose(m: Affine, w: f64, h: f64, flip_v: bool, tol: f64) -> std::result::Result<(GeomBox, f64), gostd::Error> {
    todo!()
}
