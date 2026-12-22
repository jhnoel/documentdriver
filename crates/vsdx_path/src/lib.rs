//! Package path holds the geometry forms of the master-less shapes vsdx
//! writes (docs/contract.md §3, object.add geom): the unit-square rect,
//! the Ellipse row, and the polyline and curve paths, whose points are
//! stored in a shape's one Geometry section as fractions of its Width
//! and Height (RelMoveTo, RelLineTo and RelCubBezTo rows, MS-VSDX
//! visio.xsd lines 3507-3517). CurveSegs is the one definition of a
//! curve through points, used by the writer to store a curve and by the
//! reader to recognise one; Parse is the reader's recognition. Pure
//! arithmetic over the tree, no I/O.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod parse;
mod path;

pub use parse::*;
pub use path::*;
