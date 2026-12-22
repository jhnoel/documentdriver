//! Package prop is the property codec table: for each writable property,
//! how to read it (the same read half the read model uses), how to write
//! it through an edit.Handle, and how to show it (the same form the views
//! show). Set uses all three to keep the round-trip rule: writing the value
//! shown is a no-op that touches no XML, and any other write must read
//! back as the value requested or fail.
//!
//! The codec machinery (Codec, Set) is the edit core's
//! (internal/ooxml/edit), shared with the docx side; the table of pptx
//! codecs is here. It imports derive and the edit layer, never the read
//! model.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod body;
mod conn;
mod custom;
mod geom_;
mod group;
mod nv;
mod paint;
mod path;
mod picture;
mod prop;
mod restore;
mod transform;

pub use body::*;
pub use conn::*;
pub use custom::*;
pub use geom_::*;
pub use group::*;
pub use nv::*;
pub use paint::*;
pub use path::*;
pub use picture::*;
pub use prop::*;
pub use restore::*;
pub use transform::*;
