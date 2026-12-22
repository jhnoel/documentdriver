use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// findCommand is the grammar and help of vsdx find.
pub(crate) fn find_command() -> Rc<cli::Command> {
    todo!()
}

/// parseLimit reads --limit: read.DefaultLimit when absent; a usage error
/// (path --limit) unless it is a decimal integer from 0 to 1<<31-1 without
/// sign or spaces, as xlsx parses it (through ascii.Digits and strconv,
/// not a copy of xlsx's loop).
pub(crate) fn parse_limit(p: &cli::Parsed) -> std::result::Result<i64, gostd::Error> {
    todo!()
}

/// runFind is the find handler (chunk C1): --limit as xlsx parses it,
/// --page checked as read checks it (checkPageValue: a value that is not a
/// page address is usage), read.Find, the result through cli.Marshal.
pub(crate) fn run_find(p: &cli::Parsed, stdout: &mut dyn std::io::Write) -> std::result::Result<(), gostd::Error> {
    todo!()
}
