//! Package apply runs a vsdx plan on a drawing: the transaction through
//! the edit layer, each op in order, the integrity gate on what the plan
//! changed, the recalculation policy of decision (c), and the edit
//! result with changed objects read back through internal/vsdx/read.
#![forbid(unsafe_code)]
// A Node hashes and compares by address.
#![allow(clippy::mutable_key_type)]

mod apply;
mod copies;
mod deleted;
mod rust;

pub use apply::*;
pub(crate) use copies::*;
pub(crate) use deleted::*;
pub use rust::*;
