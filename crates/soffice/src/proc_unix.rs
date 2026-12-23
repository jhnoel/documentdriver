use std::os::unix::process::CommandExt;
use std::process::{Child, Command, Stdio};

/// setProcessGroup puts the command in its own process group.
pub(crate) fn set_process_group(cmd: &mut Command) {
    cmd.process_group(0);
}

/// killGroup kills the command's whole process group. std cannot signal a
/// group, so the shell's built-in kill does. The group is still the
/// command's own when it has exited: the watchdog's watcher is in it until
/// this kills it.
pub(crate) fn kill_group(child: &mut Child) {
    let mut kill = Command::new("/bin/sh");
    kill.args([
        "-c",
        "kill -s KILL -- \"-$1\"",
        "kill",
        &child.id().to_string(),
    ]);
    kill.stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    if kill.status().is_err() {
        // No shell could be started. The command itself dies here (an error
        // says it has exited), and the watcher kills the rest of the group
        // when the guard closes the watch pipe.
        drop(child.kill());
    }
}
