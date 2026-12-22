//! Package cellfmt derives a cell's format, as range.format writes it and
//! read --detail styles shows it, from the styles part's lists as stored
//! (the bytes of each numFmt, font, fill, border and cellXfs xf). It is
//! pure: strings in, values out, no tree and no I/O. The edit layer's
//! style kernel and the read side both use it, so what read shows is
//! what range.format takes.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod dxf;
mod elements;
mod format;

pub use dxf::*;
pub use elements::*;
pub use format::*;
