//! Command documentdriver reads, edits and creates Word, PowerPoint,
//! Excel and Visio documents: documentdriver [<format>] <command>
//! [arguments]. It is the module's one executable: the four formats'
//! applications (internal/<format>/cli) behind internal/cli's dispatch.
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md).
#![forbid(unsafe_code)]
// Skeleton allowances: remove them once every body is ported.
#![allow(warnings, clippy::all)]

mod main_;

pub use main_::*;

/// Runs the program.
fn main() {
    main_::main()
}
