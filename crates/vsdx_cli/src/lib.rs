//! Package vsdxcli is the program's vsdx format: it reads, edits and
//! creates Microsoft Visio drawings (docs/vsdx-design.md).
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]

mod app;
mod apply;
mod compact;
mod create;
mod find;
mod fonts;
mod guide;
mod help;
mod instead;
mod media;
mod read;
mod render_;
mod xml;

pub use app::*;
pub(crate) use apply::*;
pub(crate) use compact::*;
pub(crate) use create::*;
pub(crate) use find::*;
pub(crate) use fonts::*;
pub use help::op_docs;
pub(crate) use help::*;
pub(crate) use media::*;
pub(crate) use read::*;
pub(crate) use render_::*;
pub(crate) use xml::*;
