//! Package place turns ShapeSheet transforms into the view's frame: page
//! space with the origin at the top-left corner, y down, in points
//! (docs/vsdx-design.md, decision b). Visio stores inches with y up from
//! the page's lower-left corner; a shape's local point p maps to its
//! parent as Pin + R(Angle) * diag(fx, fy) * (p - LocPin), Angle in
//! radians counter-clockwise and the flips about the pin, before the
//! rotation (format notes section 3). Group children compose with their
//! groups. The box the view shows is geom.Decompose of the composed map,
//! as pptx shows a group child. Pure arithmetic, no tree.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod place;
mod text;
mod unplace;

pub use place::*;
pub use text::*;
pub use unplace::*;
