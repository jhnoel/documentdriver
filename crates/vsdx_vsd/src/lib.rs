//! Package vsd is the Visio vocabulary of the vsdx CLI: the namespaces a
//! part may use, the element and cell names the reader looks for, unit
//! conversion from the stored inches and radians, the style category of
//! a cell, and the agent addresses (docs/vsdx-contract-draft.md, section
//! 6). No other vsdx package spells a Visio namespace or an address
//! prefix (archtest's vsdx vocabulary rule, chunk W1).
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod address;
mod arrows;
mod category;
mod colors;
mod deleted;
mod doc;
mod names;
mod ns;
mod shown;
mod units;

pub use address::*;
pub use arrows::*;
pub use category::*;
pub use colors::*;
pub use deleted::*;
pub use doc::*;
pub use names::*;
pub use ns::*;
pub use shown::*;
pub use units::*;
