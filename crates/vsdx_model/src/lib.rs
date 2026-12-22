//! Package model is the read model of one Visio page or master: its
//! objects in paint order with their effective values (after master and
//! style inheritance), the glue between them as a graph, its layers,
//! the hazards it already has and the notes about what was left out. It
//! is a projection only and is never serialised back into the file.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod build;
mod cells;
mod connects;
mod drawing;
mod drawtext;
mod finite;
mod formats;
mod geometry;
mod glued;
mod hyperlinks;
mod model;
mod object;
mod offpage;
mod origins;
mod pagesheet;
mod paint;
mod path;
mod picture;
mod props;
mod textblock;
mod textobj;
mod visit;

pub use build::*;
pub use cells::*;
pub use connects::*;
pub use drawing::*;
pub use drawtext::*;
pub use finite::*;
pub use formats::*;
pub use geometry::*;
pub use glued::*;
pub use hyperlinks::*;
pub use model::*;
pub use object::*;
pub use offpage::*;
pub use origins::*;
pub use pagesheet::*;
pub use paint::*;
pub use path::*;
pub use picture::*;
pub use props::*;
pub use textblock::*;
pub use textobj::*;
pub use visit::*;
