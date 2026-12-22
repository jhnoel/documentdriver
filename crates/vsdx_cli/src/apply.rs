use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// applyCommand is the grammar and help of vsdx apply.
pub(crate) fn apply_command() -> Rc<cli::Command> {
    todo!()
}

/// defaultClock is the fixed clock of deterministic mode when --seed is
/// given without --clock, as pptx apply's.
// PORT: the Go variable defaultClock (apply.go:46); use a LazyLock or thread_local if building it per call costs.
pub(crate) fn default_clock() -> gostd::time::Time {
    todo!()
}

/// runApply is the apply handler (chunk A2): the plan through
/// ops.ParsePlan, apply.Run, the result as pptx apply prints it.
pub(crate) fn run_apply(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
