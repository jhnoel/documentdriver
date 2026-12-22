use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// createCommand is the grammar and help of vsdx create.
pub(crate) fn create_command() -> Rc<cli::Command> {
    todo!()
}

/// runCreate is the create handler (chunk CR1): -o required (usage, path
/// -o), the optional plan through ops.ParsePlan, create.Run, the result
/// as xlsx create prints it; --seed and --clock as pptx apply's hidden
/// flags (ids.Fixed) for deterministic output.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
