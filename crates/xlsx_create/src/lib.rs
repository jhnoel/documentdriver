//! Package create is `xlsx create` (docs/xlsx-contract-draft.md, §4;
//! decision 14): a blank workbook authored in code (template.go), with an
//! optional plan applied to it.
#![forbid(unsafe_code)]

mod create;
mod template;

pub use create::*;
pub use template::*;
