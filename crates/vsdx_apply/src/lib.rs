//! Package apply runs a vsdx plan on a drawing: the transaction through
//! the edit layer, each op in order, the integrity gate on what the plan
//! changed, the recalculation policy of decision (c), and the edit
//! result with changed objects read back through internal/vsdx/read.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod apply;
mod copies;
mod deleted;

pub use apply::*;
pub use copies::*;
pub use deleted::*;
