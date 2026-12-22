//! Package tree is a lossless XML tree for OOXML parts. A custom tokenizer
//! keeps each node's original byte span, attribute order, namespace prefixes,
//! quote style and whitespace. Untouched nodes are written back by copying
//! their original bytes; a modified node re-emits only what changed.
//!
//! It does not use encoding/xml, which loses prefixes and spans.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod attrs;
mod chars;
mod edit;
mod find;
mod iter;
mod links;
mod node;
mod ns;
mod nsstack;
mod parse;
mod restore;
mod slab;
mod span;
mod write;

pub use attrs::*;
pub use chars::*;
pub use edit::*;
pub use find::*;
pub use iter::*;
pub use links::*;
pub use node::*;
pub use ns::*;
pub use nsstack::*;
pub use parse::*;
pub use restore::*;
pub use slab::*;
pub use span::*;
pub use write::*;
