//! Package derive computes facts the file already implies: group transforms,
//! connector endpoints, connection sites, resolved colours and inherited
//! placeholder values. Each is arithmetic or a table lookup and is inverted on
//! write where it applies. It never decides a position, route, size or style;
//! when a fact cannot be derived faithfully it is omitted, never defaulted.
#![forbid(unsafe_code)]

mod body;
mod color;
mod custgeom;
mod finite;
mod geometry;
mod guides;
mod inherit;
mod mc;
mod newslide;
mod notes;
mod ns;
mod paint;
mod picture;
#[rustfmt::skip] // a generated table, one entry a line
mod presets_table;
mod prstcolors_table;
mod table;
mod units;
mod val;
mod xform;
mod xfrm_read;

pub use body::*;
pub use color::*;
pub use custgeom::*;
pub use finite::*;
pub use geometry::*;
pub use guides::*;
pub use inherit::*;
pub use mc::*;
pub use newslide::*;
pub use notes::*;
pub use ns::*;
pub use paint::*;
pub use picture::*;
pub(crate) use presets_table::*;
pub(crate) use prstcolors_table::*;
pub use table::*;
pub use units::*;
pub use val::*;
pub use xform::*;
pub use xfrm_read::*;

#[cfg(test)]
mod tests;
