use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// createHelp is `xlsx help create`'s body (chunk G19b).
pub(crate) const CREATE_HELP: &str = "Writes a new workbook with one empty sheet, Sheet1, and applies the plan to it when one is given.";

/// runCreate is the create handler (chunk G19b): -o is required (usage,
/// path -o, without it); the optional plan through ops.ParsePlan; a plan
/// with base is invalid_plan (path base); create.Run; the result
/// {"dry_run","saved","new_base"} plus the plan's aliases, changed,
/// deleted and hazards when there is a plan.
pub(crate) fn run_create(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
