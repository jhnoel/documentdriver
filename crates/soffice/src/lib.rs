//! Package soffice runs LibreOffice (and the other helper binaries the
//! tools call) so that nothing outlives the call: the command runs in its
//! own process group, and the whole group is killed on timeout, after it
//! exits (soffice starts a soffice.bin child that can stay behind
//! otherwise) and, on Unix, when the calling process itself dies (a test
//! binary killed by go test -timeout, a CLI killed by its caller). pptx
//! render and xlsx --recalc share it.
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

// PORT: not generated: proc_other.go (build constraints exclude it).
mod find;
mod guard_unix;
mod pipe_unix;
mod proc_unix;
mod run;
mod within;

pub use find::*;
pub use guard_unix::*;
pub use pipe_unix::*;
pub use proc_unix::*;
pub use run::*;
pub use within::*;
