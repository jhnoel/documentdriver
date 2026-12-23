//! Package geom is the plane geometry the formats share: points, affine
//! maps in the SVG matrix convention, and the box, rotation and flips a
//! view shows for a placed object. It knows no format: pptx stores EMU and
//! DrawingML transforms, vsdx stores inches and ShapeSheet pins, and both
//! build an Affine from what they store and show a Box decomposed from it.
//! The y axis points down, as on screen.
#![forbid(unsafe_code)]

mod geom;
#[cfg(test)]
mod geom_test;
mod side;
#[cfg(test)]
mod side_test;

pub use geom::*;
pub use side::*;
