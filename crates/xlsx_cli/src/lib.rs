//! Package xlsxcli is the program's xlsx format: it reads, edits and
//! creates Excel workbooks (docs/design.md, xlsx).
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]

mod app;
mod apply;
mod create;
mod find;
mod flags;
mod guide;
mod hazards;
mod help;
mod instead;
mod read;
mod values;

pub use app::*;
use apply::*;
use create::*;
use find::*;
use flags::*;
use hazards::*;
pub use help::op_docs;
use help::*;
use read::*;
use values::*;
