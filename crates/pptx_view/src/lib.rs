//! Package view serialises the model as JSON and SVG. Both views carry the
//! same ids and values, and neither parses OOXML itself.
#![forbid(unsafe_code)]

mod json;
mod svg;
mod svg_table;
mod view;

pub use json::*;
pub use svg::*;
pub use view::*;
