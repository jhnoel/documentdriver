use gostd::Result;
use std::process::{Child, Command, Stdio};

/// setProcessGroup does nothing on non-Unix systems.
pub(crate) fn set_process_group(_cmd: &mut Command) {}

/// killGroup kills the command's process.
pub(crate) fn kill_group(child: &mut Child) {
    // An error says the process has exited.
    drop(child.kill());
}

/// guard runs the command directly on non-Unix systems: nothing kills it
/// when the calling process dies.
pub(crate) struct Guard;

/// newGuard returns the guard of a run.
pub(crate) fn new_guard(_args: &[&str]) -> Result<Guard> {
    Ok(Guard)
}

impl Guard {
    /// command returns the command that runs path with args.
    pub(crate) fn command(&mut self, path: &str, args: &[&str]) -> Command {
        let mut cmd = Command::new(path);
        cmd.args(args).stdin(Stdio::null());
        cmd
    }

    /// close does nothing on non-Unix systems.
    pub(crate) fn close(self) -> Result<()> {
        Ok(())
    }
}
