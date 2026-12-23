//! Package model is the read model of one Visio page or master: its
//! objects in paint order with their effective values (after master and
//! style inheritance), the glue between them as a graph, its layers,
//! the hazards it already has and the notes about what was left out. It
//! is a projection only and is never serialised back into the file.
#![forbid(unsafe_code)]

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
pub use connects::side_of;
pub(crate) use connects::*;
pub use drawing::*;
pub use drawtext::*;
pub(crate) use finite::*;
pub(crate) use formats::*;
pub(crate) use geometry::*;
pub(crate) use glued::*;
pub(crate) use hyperlinks::*;
pub use model::*;
pub(crate) use object::*;
pub(crate) use offpage::*;
pub use pagesheet::*;
pub(crate) use paint::*;
pub(crate) use path::*;
pub use picture::*;
pub(crate) use props::*;
pub(crate) use textblock::*;
pub(crate) use textobj::*;
pub use visit::*;

#[cfg(test)]
mod model_test;
