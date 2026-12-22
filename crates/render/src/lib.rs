//! Package render rasterises a page through headless LibreOffice (PDF, then
//! PNG) and draws id, site and glue overlays from the model in the same
//! coordinate system. The render is for checking, not proof.
#![forbid(unsafe_code)]
// `!(x > 0.0)` is how a NaN is refused with the rest.
#![allow(clippy::neg_cmp_op_on_partial_ord)]

mod budget;
mod faces;
mod flags;
mod flatten;
mod font7x13;
mod hatch;
mod jpegscans;
mod layout;
mod metrics;
mod overlay;
mod raster;
mod render;
mod scene;
mod sort;
mod svg;
#[cfg(test)]
mod tests;

pub use budget::*;
pub use faces::*;
pub use flags::*;
pub use flatten::*;
use font7x13::*;
pub use hatch::*;
pub use layout::*;
pub use metrics::*;
pub use overlay::*;
pub use raster::*;
pub use render::*;
pub use scene::*;
pub use svg::*;
