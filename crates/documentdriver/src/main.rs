//! Command documentdriver reads, edits and creates Word, PowerPoint,
//! Excel and Visio documents: documentdriver [<format>] <command>
//! [arguments]. It is the module's one executable: the four formats'
//! applications (internal/<format>/cli) behind internal/cli's dispatch.
//! Its command line, results and errors follow the agent contract
//! (docs/contract.md).
#![forbid(unsafe_code)]

mod main_;
mod stdio;

#[cfg(test)]
mod main_test;

/// Runs the program.
fn main() -> std::process::ExitCode {
    main_::main()
}
