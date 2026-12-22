//! Package geom is the plane geometry the formats share: points, affine
//! maps in the SVG matrix convention, and the box, rotation and flips a
//! view shows for a placed object. It knows no format: pptx stores EMU and
//! DrawingML transforms, vsdx stores inches and ShapeSheet pins, and both
//! build an Affine from what they store and show a Box decomposed from it.
//! The y axis points down, as on screen.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod geom;

pub use geom::*;
