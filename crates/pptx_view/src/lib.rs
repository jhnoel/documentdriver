//! Package view serialises the model as JSON and SVG. Both views carry the
//! same ids and values, and neither parses OOXML itself.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod json;
mod svg;
mod svg_table;
mod view;

pub use json::*;
pub use svg::*;
pub use svg_table::*;
pub use view::*;
