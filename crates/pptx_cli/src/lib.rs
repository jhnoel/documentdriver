//! Package pptxcli is the program's pptx format: it reads and edits the
//! diagrams in PowerPoint decks as native, editable DrawingML objects.
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md), through internal/cli. cmd/documentdriver is the only
//! executable that carries it.
#![forbid(unsafe_code)]

mod app;
mod apply;
mod create;
mod debug;
mod find;
mod guide;
mod instead;
mod marks;
mod read;
mod render_;

pub use app::*;
pub use apply::op_docs;
pub(crate) use apply::*;
pub use create::EXAMPLE;
pub(crate) use create::*;
pub(crate) use debug::*;
pub(crate) use find::*;
pub(crate) use marks::*;
pub(crate) use read::*;
pub(crate) use render_::*;
