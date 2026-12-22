use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// Run executes name with args in dir ("" for the current directory),
/// bounded by timeout, and returns its combined output. On timeout the
/// error wraps context.DeadlineExceeded. Either way the process group is
/// killed before Run returns, and the IPC pipe LibreOffice made for the
/// run's -env:UserInstallation profile, left behind when it was killed, is
/// removed. On Unix the group is also killed when the calling process dies
/// before Run returns (see guard).
///
/// The output is returned beside the error: callers show it with either.
pub fn run(timeout: gostd::time::Duration, dir: &str, name: &str, args: &[&str]) -> (Vec<u8>, Option<gostd::Error>) {
    todo!()
}
