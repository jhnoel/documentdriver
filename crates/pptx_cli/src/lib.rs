//! Package pptxcli is the program's pptx format: it reads and edits the
//! diagrams in PowerPoint decks as native, editable DrawingML objects.
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod app;
mod apply;
mod debug;
mod marks;
mod read;
mod render_;

pub use app::*;
pub use apply::*;
pub use debug::*;
pub use marks::*;
pub use read::*;
pub use render_::*;
