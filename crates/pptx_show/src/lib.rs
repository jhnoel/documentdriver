//! Package show formats property values exactly as the JSON view shows
//! them. The view and the property codecs (internal/pptx/ops/prop) both use it,
//! so a value shown on read and the value a codec compares on write are
//! the same string. It sees derive's values only, never the read model.
#![forbid(unsafe_code)]

mod body;
mod number;
mod picture;
mod show;
#[cfg(test)]
mod tests;
mod token;

pub use body::*;
pub(crate) use number::*;
pub use picture::*;
pub use show::*;
pub use token::*;
