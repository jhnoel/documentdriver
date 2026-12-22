//! Package tree is a lossless XML tree for OOXML parts. A custom tokenizer
//! keeps each node's original byte span, attribute order, namespace prefixes,
//! quote style and whitespace. Untouched nodes are written back by copying
//! their original bytes; a modified node re-emits only what changed.
//!
//! It does not use encoding/xml, which loses prefixes and spans.
#![forbid(unsafe_code)]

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
mod scan_borrowed;
mod slab;
mod span;
mod write;

pub(crate) use attrs::*;
pub use chars::*;
pub use edit::*;
pub(crate) use iter::*;
pub use node::*;
pub use ns::*;
pub use nsstack::*;
pub use parse::*;
pub use scan_borrowed::*;
pub use slab::*;

#[cfg(test)]
mod depth_test;
#[cfg(test)]
mod edit_test;
#[cfg(test)]
mod fuzz_test;
#[cfg(test)]
mod iter_test;
#[cfg(test)]
mod nametables_test;
#[cfg(test)]
mod nsstack_test;
#[cfg(test)]
mod restore_test;
#[cfg(test)]
mod roundtrip_test;
#[cfg(test)]
mod scan_borrowed_test;
#[cfg(test)]
mod slab_test;
#[cfg(test)]
mod span_test;
#[cfg(test)]
mod xmlchar_test;
