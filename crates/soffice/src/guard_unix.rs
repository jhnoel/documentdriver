use crate::*;
use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::sync::LazyLock;

/// watchdog is the /bin/sh script every command runs under. Its
/// arguments are the number of pipe paths, the paths, then the command.
/// It starts a watcher in the background, in the command's process group,
/// that blocks reading fd 3, then execs the command (so the command keeps
/// the shell's process id, exit status and group) with fd 3 closed. fd 3
/// is the read end of a pipe whose only write end the calling Go process
/// holds (Go opens pipes close-on-exec, so no other child inherits it);
/// when that process dies, however it dies, the kernel closes the write
/// end, the watcher's read returns at end of file, and the watcher removes
/// the run's LibreOffice pipes and kills the whole group, itself included.
/// (The removal comes first because the kill ends the watcher too; a pipe
/// LibreOffice makes in between is left stale, and the next Run with that
/// profile removes it at its start.) While Run is live, Run itself kills the group after the
/// command, the watcher with it.
pub(crate) const WATCHDOG: &str = "n=$1; shift; pipes=\nwhile [ \"$n\" -gt 0 ]; do pipes=\"$pipes\n$1\"; shift; n=$((n-1)); done\n(\n\tread -r _ <&3\n\tIFS='\n'\n\tfor p in $pipes; do [ -S \"$p\" ] && rm -f \"$p\"; done\n\tkill -KILL 0\n) </dev/null >/dev/null 2>&1 &\nexec \"$@\" 3<&-\n";

/// guard starts a command under the watchdog and owns the pipe whose
/// write end keeps the watchdog's watcher waiting.
#[derive(Clone)]
pub(crate) struct Guard {
    pub(crate) path: String,
    pub(crate) args: Vec<String>,
    /// LibreOffice IPC pipes of the run, removed when stale
    pub(crate) pipes: Vec<String>,
    /// the watch pipe: r goes to the child as fd 3, w stays here
    pub(crate) r: Option<Rc<std::fs::File>>,
    pub(crate) w: Rc<std::fs::File>,
}

/// newGuard makes the watch pipe for running path with args and works
/// out the run's LibreOffice pipe paths (removing stale ones now).
pub(crate) fn new_guard(path: &str, args: &[String]) -> std::result::Result<Guard, gostd::Error> {
    todo!()
}

impl Guard {
    /// command returns the /bin/sh command that runs the watchdog over path
    /// with args, with the read end of the watch pipe as fd 3.
    pub(crate) fn command(&self, ctx: ()) -> Rc<std::process::Command> {
        todo!()
    }

    /// started closes this process's copy of the read end once the child has
    /// its own (or failed to start).
    pub(crate) fn started(&mut self) {
        todo!()
    }

    /// close releases the watch pipe, after Run killed the group, and removes
    /// the run's LibreOffice pipes that are left with no listener.
    pub(crate) fn close(&mut self) -> std::result::Result<(), gostd::Error> {
        todo!()
    }
}
