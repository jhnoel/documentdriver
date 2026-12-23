//! The part of the agent contract (docs/contract.md) that every format
//! shares: the command-line grammar, the errors object and exit codes, JSON
//! output, the plan envelope and its decoder, and the operation reference
//! generated from a format's op table.
//!
//! It knows nothing about any format and imports none. Go's reflection over
//! struct tags is `#[derive(cli::Plan)]` here; crates/godrive/README.md is
//! the guide.
#![forbid(unsafe_code)]
// Go returns *cli.Error; an error ends the command, so its size is no cost.
#![allow(clippy::result_large_err, clippy::type_complexity)]

extern crate self as cli;

mod app;
mod args;
mod chars;
mod decode;
mod encoder;
mod enum_;
mod errors;
mod exist;
mod guide;
mod help;
mod near;
mod ophelp;
mod optable;
mod output;
mod plan;
mod program;
mod region;
mod seed;
mod size;
mod snake;
mod types;
mod value;

pub use app::*;
pub use args::*;
pub use chars::*;
pub use decode::*;
pub use encoder::*;
pub use enum_::*;
pub use errors::*;
pub use exist::*;
pub use godrive::{Plan, ToJson};
pub use guide::*;
pub use help::*;
pub use near::*;
pub use ophelp::*;
pub use optable::*;
pub use output::*;
pub use plan::*;
pub use program::*;
pub use region::*;
pub use seed::*;
pub use size::*;
pub use snake::*;
pub use types::*;
pub use value::*;

/// The contract version this code implements.
pub const CONTRACT: i64 = 1;
