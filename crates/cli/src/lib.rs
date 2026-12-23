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

mod alias;
mod app;
mod args;
mod chars;
mod color;
mod decode;
mod encoder;
mod enum_;
mod errors;
mod exist;
mod form;
mod guide;
mod help;
mod length;
mod line;
mod near;
mod no_op;
mod ophelp;
mod optable;
mod output;
mod plan;
mod plan_schema;
mod program;
mod refusals;
mod region;
mod result_keys;
mod seed;
mod sides;
mod size;
mod snake;
mod suggest;
mod token;
mod topics;
mod types;
mod value;
mod words;

pub use alias::*;
pub use app::*;
pub use args::*;
pub use chars::*;
pub use color::*;
pub use decode::*;
pub use encoder::*;
pub use enum_::*;
pub use errors::*;
pub use exist::*;
pub use form::*;
pub use godrive::{Plan, ToJson};
pub use guide::*;
pub use help::*;
pub use length::*;
pub use line::*;
pub use near::*;
pub use no_op::*;
pub use ophelp::*;
pub use optable::*;
pub use output::*;
pub use plan::*;
pub use plan_schema::*;
pub use program::*;
pub use refusals::*;
pub use region::*;
pub use result_keys::*;
pub use seed::*;
pub use sides::*;
pub use size::*;
pub use snake::*;
pub use suggest::*;
pub use token::*;
pub use topics::*;
pub use types::*;
pub use value::*;
pub use words::*;
