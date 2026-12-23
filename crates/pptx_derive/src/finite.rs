use crate::*;

gostd::sentinel! {
    /// ErrNotFinite is returned when a transform, under its groups, is not made
    /// of finite numbers, so it has no box to show.
    pub fn err_not_finite = "transform is not finite"
}

/// finite reports whether every value is a number other than an infinity.
/// Values are derived from what a document stores, so a sum or product can
/// overflow.
pub(crate) fn finite(vs: &[f64]) -> bool {
    vs.iter().all(|v| v.is_finite())
}

/// finiteBox reports whether a placed object's map and box are finite.
pub(crate) fn finite_box(m: &Affine, b: &Xfrm) -> bool {
    finite(&[m.a, m.b, m.c, m.d, m.e, m.f, b.x, b.y, b.w, b.h, b.rot])
}
