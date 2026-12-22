//! Package docxcli is the program's docx format: it reads, edits and
//! creates Word documents (text, tables, sections, comments, tracked
//! changes and equations).
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod app;
mod apply;
mod create;
mod diff;
mod read;
mod validate;
mod xml;

pub use app::*;
pub use apply::*;
pub use create::*;
pub use diff::*;
pub use read::*;
pub use validate::*;
pub use xml::*;
