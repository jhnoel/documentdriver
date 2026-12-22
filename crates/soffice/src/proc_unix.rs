use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// setProcessGroup puts the command in its own process group killed on cancellation.
pub(crate) fn set_process_group(cmd: &mut std::process::Command) {
    todo!()
}

/// killGroup kills the command's whole process group if it has started.
pub(crate) fn kill_group(cmd: Option<&std::process::Command>) {
    todo!()
}
