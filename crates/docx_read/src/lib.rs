//! Package read is the docx read surface: the read and find commands,
//! in the shape of the agent contract (docs/contract.md): base and notes
//! on every result, snake_case keys, addresses in the form a plan takes
//! them, one comment thread shape, and no nulls. Reading never changes a
//! document.
#![forbid(unsafe_code)]
// Nodes are arena handles compared and hashed by identity.
#![allow(clippy::mutable_key_type)]

mod anchors;
mod assets;
mod bookmarks;
mod comments;
mod compact;
mod document;
mod find;
mod json;
mod limit;
mod measures;
mod properties;
mod read;
#[cfg(test)]
mod redundant_test;
mod revisions;
mod runcontent;
mod sections;
mod stories;
mod styles;
#[cfg(test)]
mod testdoc;
mod units;

pub(crate) use anchors::*;
pub(crate) use assets::*;
pub(crate) use bookmarks::*;
pub use comments::*;
pub(crate) use compact::*;
pub use document::*;
pub use find::*;
pub use json::*;
pub use limit::*;
pub(crate) use measures::*;
pub(crate) use properties::*;
pub use read::*;
pub(crate) use revisions::*;
pub(crate) use runcontent::*;
pub(crate) use sections::*;
pub(crate) use stories::*;
pub(crate) use styles::*;
pub use units::*;
