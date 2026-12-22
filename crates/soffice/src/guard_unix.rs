use crate::*;
use gostd::Result;
use std::io::{PipeReader, PipeWriter};
use std::process::{Command, Stdio};

/// watchdog is the /bin/sh script every command runs under. Its
/// arguments are the number of pipe paths, the paths, then the command.
/// It starts a watcher in the background, in the command's process group,
/// that blocks reading fd 3, then execs the command (so the command keeps
/// the shell's process id, exit status and group) with fd 3 closed. fd 3
/// is the read end of a pipe whose only write end the calling process
/// holds (std opens pipes close-on-exec, so no other child inherits it);
/// when that process dies, however it dies, the kernel closes the write
/// end, the watcher's read returns at end of file, and the watcher removes
/// the run's LibreOffice pipes and kills the whole group, itself included.
/// (The removal comes first because the kill ends the watcher too; a pipe
/// LibreOffice makes in between is left stale, and the next run with that
/// profile removes it at its start.) While run is live, run itself kills
/// the group after the command, the watcher with it.
///
/// std passes a child only the three standard descriptors, so the pipe
/// arrives as standard input; the first line moves it to fd 3 and gives
/// the command the null device in its place.
const WATCHDOG: &str = r#"exec 3<&0 </dev/null
n=$1; shift; pipes=
while [ "$n" -gt 0 ]; do pipes="$pipes
$1"; shift; n=$((n-1)); done
(
	read -r _ <&3
	IFS='
'
	for p in $pipes; do [ -S "$p" ] && rm -f "$p"; done
	kill -KILL 0
) </dev/null >/dev/null 2>&1 &
exec "$@" 3<&-
"#;

/// guard starts a command under the watchdog and owns the pipe whose
/// write end keeps the watchdog's watcher waiting.
pub(crate) struct Guard {
    /// LibreOffice IPC pipes of the run, removed when stale
    pipes: Vec<String>,
    /// the watch pipe: r goes to the child, w stays here
    r: Option<PipeReader>,
    w: PipeWriter,
}

/// newGuard makes the watch pipe for a run with args and works out the
/// run's LibreOffice pipe paths (removing stale ones now).
pub(crate) fn new_guard(args: &[&str]) -> Result<Guard> {
    let pipes = run_pipes(args)?;
    let (r, w) = std::io::pipe()
        .map_err(|e| gostd::errorf!("soffice: watch pipe: {}", gostd::errors::io_text(&e)))?;
    Ok(Guard {
        pipes,
        r: Some(r),
        w,
    })
}

impl Guard {
    /// command returns the /bin/sh command that runs the watchdog over path
    /// with args. It owns the read end of the watch pipe: dropping it, once
    /// the child has its own (or failed to start), closes this process's.
    pub(crate) fn command(&mut self, path: &str, args: &[&str]) -> Command {
        let mut cmd = Command::new("/bin/sh");
        cmd.args([
            "-c",
            WATCHDOG,
            "soffice-watchdog",
            &self.pipes.len().to_string(),
        ]);
        cmd.args(self.pipes.iter().map(|p| gostd::os::path(p).into_owned()))
            .arg(gostd::os::path(path).as_os_str())
            .args(args.iter().map(|a| gostd::os::path(*a).into_owned()));
        cmd.stdin(self.r.take().map_or_else(Stdio::null, Stdio::from));
        cmd
    }

    /// close releases the watch pipe, after run killed the group, and removes
    /// the run's LibreOffice pipes that are left with no listener.
    pub(crate) fn close(self) -> Result<()> {
        drop(self.w);
        let errs = self
            .pipes
            .iter()
            .filter_map(|p| remove_stale(p).err())
            .collect();
        gostd::errors::join(errs).map_or(Ok(()), Err)
    }
}
