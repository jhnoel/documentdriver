//! Package create is `xlsx create` (docs/xlsx-contract-draft.md, §4;
//! decision 14): a blank workbook authored in code (template.go), with an
//! optional plan applied to it.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod create;
mod template;

pub use create::*;
pub use template::*;
