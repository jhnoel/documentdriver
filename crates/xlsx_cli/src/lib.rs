//! Package xlsxcli is the program's xlsx format: it reads, edits and
//! creates Excel workbooks (docs/design.md, xlsx).
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod app;
mod apply;
mod create;
mod find;
mod flags;
mod hazards;
mod help;
mod read;
mod values;

pub use app::*;
pub use apply::*;
pub use create::*;
pub use find::*;
pub use flags::*;
pub use hazards::*;
pub use help::*;
pub use read::*;
pub use values::*;
