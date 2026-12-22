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
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod aliases;
mod apply;
mod changed;
mod deleted;
mod narrow;
mod units;

pub use aliases::*;
pub use apply::*;
pub use changed::*;
pub use deleted::*;
pub use narrow::*;
pub use units::*;
