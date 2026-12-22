//! Package read is the docx read surface: the read and find commands,
//! in the shape of the agent contract (docs/contract.md): base and notes
//! on every result, snake_case keys, addresses in the form a plan takes
//! them, one comment thread shape, and no nulls. Reading never changes a
//! document.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod anchors;
mod assets;
mod bookmarks;
mod comments;
mod compact;
mod document;
mod entries;
mod find_match;
mod json;
mod measures;
mod properties;
mod read;
mod revisions;
mod runcontent;
mod sections;
mod stories;
mod styles;
mod units;

pub use anchors::*;
pub use assets::*;
pub use bookmarks::*;
pub use comments::*;
pub use compact::*;
pub use document::*;
pub use entries::*;
pub use find_match::*;
pub use json::*;
pub use measures::*;
pub use properties::*;
pub use read::*;
pub use revisions::*;
pub use runcontent::*;
pub use sections::*;
pub use stories::*;
pub use styles::*;
pub use units::*;
