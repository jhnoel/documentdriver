//! Package laws is the format-neutral harness for the write laws every
//! property and operation lands with. A format describes one law suite as
//! a Suite: how to read the targets of a document and their values, how
//! to show a value, the operation that sets one, how to vary one, how to
//! apply operations as a plan, and its units; check then runs the five
//! laws on a document:
//!
//!   - identity: every target written back as read, in one plan, leaves
//!     the file's bytes and mtime unchanged;
//!   - inverse: a varied value set on one target reads back as set, or the
//!     plan is refused (Suite::refused);
//!   - untargeted: that plan leaves every other part byte for byte, and in
//!     the target's part the own bytes of every unit the target does not
//!     own (nested units masked);
//!   - atomicity: a failure at operation k of a plan, and at each save
//!     stage before the rename (first and second occurrence), leaves the
//!     file identical with no temporary file; a failure after the rename
//!     is not reported;
//!   - sequencing: an operation and its exact inverse in one plan write
//!     nothing (or show the same, for sticky targets), and [a, b] equals
//!     [a] then [b], part for part.
//!
//! Only tests use it, as a dev-dependency; it depends on no format. A
//! broken law panics with every failure of the check.
#![forbid(unsafe_code)]

mod files;
mod mode;
mod scaling;
mod suite;
mod untargeted;

pub use files::*;
pub use mode::*;
pub use scaling::*;
pub use suite::*;
pub use untargeted::*;

#[cfg(test)]
mod laws_test;
