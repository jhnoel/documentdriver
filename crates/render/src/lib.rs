//! Package render rasterises a page through headless LibreOffice (PDF, then
//! PNG) and draws id, site and glue overlays from the model in the same
//! coordinate system. The render is for checking, not proof.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod faces;
mod flags;
mod flatten;
mod font7x13;
mod hatch;
mod layout;
mod metrics;
mod overlay;
mod raster;
mod render;
mod scene;
mod svg;

pub use faces::*;
pub use flags::*;
pub use flatten::*;
pub use font7x13::*;
pub use hatch::*;
pub use layout::*;
pub use metrics::*;
pub use overlay::*;
pub use raster::*;
pub use render::*;
pub use scene::*;
pub use svg::*;
