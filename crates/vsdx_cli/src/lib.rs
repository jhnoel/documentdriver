//! Package vsdxcli is the program's vsdx format: it reads, edits and
//! creates Microsoft Visio drawings (docs/vsdx-design.md).
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod app;
mod apply;
mod compact;
mod create;
mod find;
mod fonts;
mod help;
mod media;
mod read;
mod render_;
mod xml;

pub use app::*;
pub use apply::*;
pub use compact::*;
pub use create::*;
pub use find::*;
pub use fonts::*;
pub use help::*;
pub use media::*;
pub use read::*;
pub use render_::*;
pub use xml::*;
