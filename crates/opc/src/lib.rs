//! Package opc reads and writes the OPC zip package. Members are read lazily,
//! untouched members are copied with zip.Writer.Copy so their compressed bytes
//! survive, a save goes to a temporary file that is renamed over the original,
//! and a no-op save writes nothing.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod contenttypes;
mod explain;
mod fault;
mod limits;
mod mainpart;
mod package;
mod reach;
mod rels;
mod save;
mod seal;
mod stored;
mod zip;

pub use contenttypes::*;
pub use explain::*;
pub use fault::*;
pub use limits::*;
pub use mainpart::*;
pub use package::*;
pub use reach::*;
pub use rels::*;
pub use save::*;
pub use seal::*;
pub use stored::*;
pub use zip::*;
