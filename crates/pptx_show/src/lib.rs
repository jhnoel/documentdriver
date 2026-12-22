//! Package show formats property values exactly as the JSON view shows
//! them. The view and the property codecs (internal/pptx/ops/prop) both use it,
//! so a value shown on read and the value a codec compares on write are
//! the same string. It sees derive's values only, never the read model.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod body;
mod picture;
mod show;

pub use body::*;
pub use picture::*;
pub use show::*;
