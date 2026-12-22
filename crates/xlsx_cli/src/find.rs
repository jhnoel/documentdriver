use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// findCommand is the grammar and help of xlsx find.
pub(crate) fn find_command() -> Rc<cli::Command> {
    todo!()
}

/// runFind is the find handler (chunk 7): --sheet checked by sheetFlag (usage
/// unless sheet:Name); the input read once; --limit as
/// parseLimit; read.Find with --view values (default) or formulas; the
/// result printed as runRead prints.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
