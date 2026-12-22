//! Package splice edits a large XML part without parsing it into a tree: a
//! Patch is a list of ordered, non-overlapping replacements of whole-node
//! spans of the part's original string, written out by streaming the
//! original bytes between them. A worksheet's sheetData and a shared
//! strings part are edited this way (docs/design.md, xlsx: Splice), so
//! that an edit costs the part's bytes plus the edits, not a tree five
//! times the part's size.
//!
//! A Patch is well formed by construction: each span must be a run of
//! whole sibling nodes inside the document element, and each replacement
//! must be well-formed content in the namespace scope it lands in. Check
//! proves both with one streaming scan of the original (memory in its
//! depth, not its size), so a caller never has to materialise the result
//! to know it parses.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod check;
mod patch;
mod writer;

pub use check::*;
pub use patch::*;
pub use writer::*;
