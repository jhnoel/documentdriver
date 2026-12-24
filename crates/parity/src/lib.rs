//! Replays recorded `documentdriver` command lines against a binary and
//! compares every observable: stdout, stderr, exit code and the files it
//! leaves behind. See `README.md` for the case format.

#![forbid(unsafe_code)]

mod case;
mod diff;
mod inflate;
mod record;
mod run;
mod zip;

pub use case::*;
pub use diff::*;
pub use inflate::*;
pub use record::*;
pub use run::*;
pub use zip::*;
