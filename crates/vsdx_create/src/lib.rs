//! Package create writes a new drawing: the blank template (one page,
//! no masters; docs/vsdx-design.md, Create) and, given a plan, that plan
//! applied to it through internal/vsdx/apply, as xlsx create does.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod create;
mod template;

pub use create::*;
pub use template::*;
