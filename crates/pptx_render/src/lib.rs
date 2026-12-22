//! Package render rasterises a slide through headless LibreOffice (PDF, then
//! PNG) and draws id, site and glue overlays from the model in the same
//! coordinate system. The render is for checking, not proof.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod render_;
mod slide;

pub use render_::*;
pub use slide::*;
