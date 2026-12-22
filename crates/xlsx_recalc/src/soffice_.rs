use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Compute runs LibreOffice on a copy of xlsx (a sealed workbook) and
/// returns its formula values (chunk G17), as the package doc says. The
/// process runs with a fresh private profile in a temporary directory
/// that is removed afterwards, with no network access asked for and no
/// GUI (--headless --norestore --nologo --nodefault --nolockcheck).
pub fn compute(xlsx: &[u8], opt: &Options) -> std::result::Result<Vec<Value>, gostd::Error> {
    todo!()
}

/// errorsJoinCleanup returns err joined with a temporary-directory cleanup failure.
pub(crate) fn errors_join_cleanup(err: Option<&gostd::Error>, cleanup: &gostd::Error) -> std::result::Result<(), gostd::Error> {
    todo!()
}
