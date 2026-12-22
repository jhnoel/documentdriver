//! Package soffice runs LibreOffice (and the other helper binaries the
//! tools call) so that nothing outlives the call: the command runs in its
//! own process group, and the whole group is killed on timeout, after it
//! exits (soffice starts a soffice.bin child that can stay behind
//! otherwise) and, on Unix, when the calling process itself dies (a test
//! binary killed by go test -timeout, a CLI killed by its caller). pptx
//! render and xlsx --recalc share it.
#![forbid(unsafe_code)]

mod find;
#[cfg(unix)]
mod guard_unix;
#[cfg(unix)]
mod pipe_unix;
#[cfg(not(unix))]
mod proc_other;
#[cfg(unix)]
mod proc_unix;
mod run;
mod within;

pub use find::*;
#[cfg(unix)]
pub(crate) use guard_unix::*;
#[cfg(unix)]
pub(crate) use pipe_unix::*;
#[cfg(not(unix))]
pub(crate) use proc_other::*;
#[cfg(unix)]
pub(crate) use proc_unix::*;
pub use run::*;
pub use within::*;

#[cfg(test)]
mod find_test;
#[cfg(all(test, unix))]
mod orphan_test;
#[cfg(all(test, unix))]
mod run_test;
#[cfg(test)]
mod within_test;
