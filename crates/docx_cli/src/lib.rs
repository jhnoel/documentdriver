//! Package docxcli is the program's docx format: it reads, edits and
//! creates Word documents (text, tables, sections, comments, tracked
//! changes and equations).
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]

mod app;
mod apply;
mod create;
mod diff;
mod guide;
mod help_rows;
mod html_help;
mod instead;
mod read;
mod refusals;
mod result_keys;
mod settings;
mod validate;
mod xml;

#[cfg(test)]
mod result_keys_test;
#[cfg(test)]
mod text_test;

pub use app::*;
pub use apply::op_docs;
pub(crate) use apply::*;
pub(crate) use create::*;
pub(crate) use diff::*;
pub(crate) use html_help::*;
pub(crate) use read::*;
pub use settings::settings;
pub(crate) use validate::*;
pub(crate) use xml::*;
