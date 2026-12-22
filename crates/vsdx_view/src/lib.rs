//! Package view is the drawing view of a vsdx page: the read model's
//! objects (built with model.Options.Draw, so their effective geometry
//! and text are resolved through masters, styles and the theme) turned
//! into a render.Scene, which render.WriteSVG writes as read --format
//! svg and render.Rasterise draws as render's PNG without LibreOffice.
//! It never reads the file itself: everything comes from the model.
//! What it cannot draw, or draws only approximately, is a note.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod lines;
mod view;

pub use lines::*;
pub use view::*;
