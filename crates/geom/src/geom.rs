use gostd::fmt::Gp;
use gostd::math;
use std::f64::consts::PI;

/// Pt is a point. The unit is the caller's.
#[derive(Copy, Clone, Debug, Default, PartialEq)]
pub struct Pt {
    pub x: f64,
    pub y: f64,
}

/// Affine is a 2D affine map in the SVG matrix(a b c d e f) convention:
///
/// ```text
/// x' = A*x + C*y + E
/// y' = B*x + D*y + F
/// ```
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
pub fn identity() -> Affine {
    Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: 0.0,
        f: 0.0,
    }
}

impl Affine {
    /// Apply maps p.
    pub fn apply(self, p: Pt) -> Pt {
        Pt {
            x: self.a * p.x + self.c * p.y + self.e,
            y: self.b * p.x + self.d * p.y + self.f,
        }
    }

    /// Vec maps the vector v (no translation).
    pub fn vec(self, v: Pt) -> Pt {
        Pt {
            x: self.a * v.x + self.c * v.y,
            y: self.b * v.x + self.d * v.y,
        }
    }

    /// Then returns the map that applies m, then n.
    pub fn then(self, n: Affine) -> Affine {
        let m = self;
        Affine {
            a: n.a * m.a + n.c * m.b,
            b: n.b * m.a + n.d * m.b,
            c: n.a * m.c + n.c * m.d,
            d: n.b * m.c + n.d * m.d,
            e: n.a * m.e + n.c * m.f + n.e,
            f: n.b * m.e + n.d * m.f + n.f,
        }
    }

    /// Invert returns the inverse map, and false if m is singular.
    pub fn invert(self) -> Option<Affine> {
        let m = self;
        let det = m.a * m.d - m.b * m.c;
        if det == 0.0 || det.is_nan() {
            return None;
        }
        let (a, b, c, d) = (m.d / det, -m.b / det, -m.c / det, m.a / det);
        Some(Affine {
            a,
            b,
            c,
            d,
            e: -(a * m.e + c * m.f),
            f: -(b * m.e + d * m.f),
        })
    }
}

/// Translate returns a translation affine map.
pub fn translate(x: f64, y: f64) -> Affine {
    Affine {
        a: 1.0,
        b: 0.0,
        c: 0.0,
        d: 1.0,
        e: x,
        f: y,
    }
}

/// Scale returns a scaling affine map.
pub fn scale(x: f64, y: f64) -> Affine {
    Affine {
        a: x,
        b: 0.0,
        c: 0.0,
        d: y,
        e: 0.0,
        f: 0.0,
    }
}

/// Rotate returns a rotation affine map in degrees, clockwise on screen.
pub fn rotate(deg: f64) -> Affine {
    let (s, c) = sin_cos_deg(deg);
    Affine {
        a: c,
        b: s,
        c: -s,
        d: c,
        e: 0.0,
        f: 0.0,
    }
}

/// SinCosDeg returns the sine and cosine of deg degrees, exact at
/// multiples of 90 degrees, so that right-angle rotations introduce no
/// rounding.
pub fn sin_cos_deg(deg: f64) -> (f64, f64) {
    let mut d = deg % 360.0;
    if d < 0.0 {
        d += 360.0;
    }
    if d == 0.0 {
        (0.0, 1.0)
    } else if d == 90.0 {
        (1.0, 0.0)
    } else if d == 180.0 {
        (0.0, -1.0)
    } else if d == 270.0 {
        (-1.0, 0.0)
    } else {
        math::sincos(d * PI / 180.0)
    }
}

/// NormDeg normalises an angle to [0, 360), snapping values within 1e-9 of
/// a whole degree count so right angles stay exact.
pub fn norm_deg(mut d: f64) -> f64 {
    d %= 360.0;
    if d < 0.0 {
        d += 360.0;
    }
    let r = d.round();
    if (d - r).abs() < 1e-9 {
        d = r;
    }
    if d >= 360.0 {
        d -= 360.0;
    }
    d
}

/// FormatNum formats a number with at most two decimals, trimming zeros.
/// It is the one formatting rule of the views' lengths and of the codecs
/// that write them, so a value shown can be compared with a value written
/// in the same form.
pub fn format_num(f: f64) -> String {
    let mut s = gostd::strconv::format_float(f, 'f', 2, 64);
    s.truncate(s.trim_end_matches('0').trim_end_matches('.').len());
    if s == "-0" { "0".to_string() } else { s }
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
        let fx = if self.flip_h { -1.0 } else { 1.0 };
        let fy = if self.flip_v { -1.0 } else { 1.0 };
        let (cx, cy) = (self.x + self.w / 2.0, self.y + self.h / 2.0);
        translate(-self.w / 2.0, -self.h / 2.0)
            .then(scale(fx, fy))
            .then(rotate(self.rot))
            .then(translate(cx, cy))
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
pub fn decompose(
    m: Affine,
    w: f64,
    h: f64,
    flip_v: bool,
    tol: f64,
) -> std::result::Result<(GeomBox, f64), gostd::Error> {
    let c = m.apply(Pt {
        x: w / 2.0,
        y: h / 2.0,
    });
    // Unit axes of the local frame mapped through m.
    let ax = m.vec(Pt { x: 1.0, y: 0.0 });
    let ay = m.vec(Pt { x: 0.0, y: 1.0 });
    let (sxl, syl) = (math::hypot(ax.x, ax.y), math::hypot(ay.x, ay.y));
    if sxl == 0.0 || syl == 0.0 {
        return Err(err_skew());
    }
    let dot = (ax.x * ay.x + ax.y * ay.y) / (sxl * syl);
    let mut dev = 0.0;
    if dot.abs() > 1e-12 {
        dev = (90.0 - math::acos(dot.clamp(-1.0, 1.0)) * 180.0 / PI).abs();
        // Keeping the x axis, the far corner moves by H sin(dev).
        if h * syl * dot.abs() > tol {
            let msg = format!(
                "{}: axes {} degrees from perpendicular",
                err_skew(),
                Gp(dev, 3)
            );
            return Err(gostd::errors::wrapping(msg, vec![err_skew()]));
        }
    }
    let det = ax.x * ay.y - ax.y * ay.x;
    let flip_h = (det < 0.0) != flip_v;
    // m's linear part is R(rot) * diag(sx*fhs, sy*fvs), so the mapped x
    // axis is fhs * sx * (cos rot, sin rot).
    let fhs = if flip_h { -1.0 } else { 1.0 };
    let rot = norm_deg(math::atan2(ax.y * fhs, ax.x * fhs) * 180.0 / PI);
    let (w, h) = (w * sxl, h * syl);
    Ok((
        GeomBox {
            x: c.x - w / 2.0,
            y: c.y - h / 2.0,
            w,
            h,
            rot,
            flip_h,
            flip_v,
        },
        dev,
    ))
}
