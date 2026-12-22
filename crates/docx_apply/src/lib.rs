//! Package apply runs a docx plan: open the package as a plan transaction,
//! repair paragraph identity, run the operations in their change mode,
//! check the result against the integrity gate and save it. Run
//! returns a Result value (outcome, diagnostic, report of the operations
//! that applied, changed parts and the markup of the changed paragraphs
//! from the HTML projection of the saved snapshot); the CLI renders it.
//!
//! A plan that changes nothing writes nothing, not even the repair of a
//! duplicate paragraph id.
#![forbid(unsafe_code)]
// Nodes key maps by identity, never by what they hold; the hooks of
// Options are optional shared closures.
#![allow(clippy::mutable_key_type, clippy::type_complexity)]

mod aliases;
mod apply;
mod changed;
mod deleted;
mod narrow;
mod units;

pub(crate) use aliases::*;
pub use apply::*;
pub use changed::*;
pub(crate) use deleted::*;
pub(crate) use narrow::*;
pub use units::*;
