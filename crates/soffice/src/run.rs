use crate::*;
use gostd::{Error, ErrorValue, Result};
use std::io::Read;
use std::process::ExitStatus;
use std::sync::mpsc::{Receiver, RecvTimeoutError, channel};
use std::sync::{Arc, Mutex, PoisonError};
use std::time::{Duration, Instant};

/// How long run waits, after the command exited or was killed, for its
/// output to end: a process that left the group can hold it open.
const WAIT_DELAY: Duration = Duration::from_secs(2);

gostd::sentinel! {
    /// The error of a run its timeout ended wraps this one (Go's
    /// `context.DeadlineExceeded`).
    pub fn err_deadline_exceeded = "context deadline exceeded"
}

gostd::sentinel! {
    /// The error of a command that succeeded but whose output was still
    /// held open after the wait delay (Go's `exec.ErrWaitDelay`).
    pub fn err_wait_delay = "exec: WaitDelay expired before I/O complete"
}

/// A command that ran and did not succeed (Go's `*exec.ExitError`).
#[derive(Clone, Copy, Debug)]
pub struct ExitError(pub ExitStatus);

impl ErrorValue for ExitError {
    /// "exit status 3" or "signal: killed".
    fn message(&self) -> String {
        #[cfg(unix)]
        {
            use std::os::unix::process::ExitStatusExt;
            if let Some(sig) = self.0.signal() {
                let core = if self.0.core_dumped() {
                    " (core dumped)"
                } else {
                    ""
                };
                return format!("signal: {}{core}", signal_text(sig));
            }
        }
        match self.0.code() {
            Some(code) => format!("exit status {code}"),
            None => self.0.to_string(),
        }
    }
}

/// The name Go's syscall package gives a signal that ends a program.
#[cfg(unix)]
fn signal_text(sig: i32) -> String {
    let mac = cfg!(target_vendor = "apple");
    let name = match sig {
        1 => "hangup",
        2 => "interrupt",
        3 => "quit",
        4 => "illegal instruction",
        5 if mac => "trace/BPT trap",
        5 => "trace/breakpoint trap",
        6 if mac => "abort trap",
        6 => "aborted",
        7 if !mac => "bus error",
        10 if mac => "bus error",
        8 => "floating point exception",
        9 => "killed",
        11 => "segmentation fault",
        13 => "broken pipe",
        14 => "alarm clock",
        15 => "terminated",
        _ => return format!("signal {sig}"),
    };
    name.to_string()
}

/// Run executes name with args in dir ("" for the current directory),
/// bounded by timeout, and returns its combined output, whether or not it
/// succeeded, and what went wrong. On timeout the error wraps
/// err_deadline_exceeded. Either way the process group is killed before run
/// returns, and the IPC pipe LibreOffice made for the run's
/// -env:UserInstallation profile, left behind when it was killed, is
/// removed. On Unix the group is also killed when the calling process dies
/// before run returns (see guard).
pub fn run(
    timeout: gostd::time::Duration,
    dir: &str,
    name: &str,
    args: &[&str],
) -> (Vec<u8>, Result<()>) {
    let started = gostd::os::look_path(name).and_then(|path| Ok((abs(&path)?, new_guard(args)?)));
    let (path, mut guard) = match started {
        Ok(s) => s,
        Err(e) => return (Vec::new(), Err(e)),
    };
    let buf = Arc::new(Mutex::new(Vec::new()));
    let ran = run_guarded(timeout, dir, &path, args, &mut guard, &buf);
    let out = std::mem::take(&mut *buf.lock().unwrap_or_else(PoisonError::into_inner));
    let errs = [ran, guard.close()]
        .into_iter()
        .filter_map(Result::err)
        .collect();
    (out, gostd::errors::join(errs).map_or(Ok(()), Err))
}

/// Returns path made absolute.
fn abs(path: &str) -> Result<String> {
    if gostd::path::is_abs(path) {
        return Ok(gostd::path::clean(path));
    }
    let cwd = std::env::current_dir()?;
    Ok(gostd::path::join(&[&gostd::os::text(cwd.as_ref()), path]))
}

/// Runs the command under guard, its output going to buf, and kills its
/// process group.
fn run_guarded(
    timeout: gostd::time::Duration,
    dir: &str,
    path: &str,
    args: &[&str],
    guard: &mut Guard,
    buf: &Arc<Mutex<Vec<u8>>>,
) -> Result<()> {
    let deadline = Instant::now() + Duration::from_nanos(timeout.max(0) as u64);
    let (mut out, write_end) = std::io::pipe()?;
    let mut cmd = guard.command(path, args);
    if !dir.is_empty() {
        cmd.current_dir(gostd::os::path(dir));
        if let Ok(pwd) = abs(dir) {
            cmd.env("PWD", gostd::os::path(&pwd).as_os_str());
        }
    }
    cmd.stdout(write_end.try_clone()?).stderr(write_end);
    set_process_group(&mut cmd);
    let child = cmd.spawn();
    // This closes this process's copies of what the child was given.
    drop(cmd);
    let mut child = child.map_err(|e| gostd::errors::path_error("fork/exec", "/bin/sh", e))?;

    let (done, ended) = channel::<()>();
    let to = Arc::clone(buf);
    let copy = move || {
        let mut chunk = [0; 32 << 10];
        while let Ok(n @ 1..) = out.read(&mut chunk) {
            to.lock()
                .unwrap_or_else(PoisonError::into_inner)
                .extend_from_slice(&chunk[..n]);
        }
        drop(done);
    };
    let copying = std::thread::Builder::new().spawn(copy);

    let mut err = match &copying {
        Ok(_) => wait(&mut child, deadline, &ended),
        Err(e) => Err(gostd::errorf!(
            "soffice: read the output: {}",
            gostd::errors::io_text(e)
        )),
    };
    if copying.is_ok()
        && ended.recv_timeout(WAIT_DELAY) == Err(RecvTimeoutError::Timeout)
        && err.is_ok()
    {
        err = Err(err_wait_delay());
    }
    // soffice may leave its child behind even on success; reap the group.
    kill_group(&mut child);
    if copying.is_err() {
        // Collects the killed command; there is nothing more to report.
        drop(child.wait());
    }
    if Instant::now() >= deadline {
        let e = err_deadline_exceeded();
        return Err(
            gostd::errorf!(wrap e; "timed out after {}: {e}", gostd::time::duration_string(timeout)),
        );
    }
    err
}

/// Waits for the command to exit, killing its group at deadline. ended
/// disconnects at the end of its output, normally when it exits: std has no
/// wait with a time limit, so this waits for that and looks at the command
/// every few milliseconds besides.
fn wait(child: &mut std::process::Child, deadline: Instant, ended: &Receiver<()>) -> Result<()> {
    let mut step = Duration::from_micros(500);
    let mut killed: Option<Instant> = None;
    loop {
        if let Some(status) = child.try_wait()? {
            return if status.success() {
                Ok(())
            } else {
                Err(Error::of(ExitError(status)))
            };
        }
        let now = Instant::now();
        match killed {
            None if now >= deadline => {
                kill_group(child);
                killed = Some(now);
                continue;
            }
            // The group could not be killed; the command itself can.
            Some(at) if now >= at + WAIT_DELAY => child.kill()?,
            _ => {}
        }
        let left = if killed.is_none() {
            deadline - now
        } else {
            step
        };
        let pause = step.min(left);
        if ended.recv_timeout(pause) == Err(RecvTimeoutError::Disconnected) {
            // The output has ended: the command is exiting, or runs on
            // without any.
            if let Some(status) = child.try_wait()? {
                return if status.success() {
                    Ok(())
                } else {
                    Err(Error::of(ExitError(status)))
                };
            }
            std::thread::sleep(pause);
        }
        step = (step * 2).min(Duration::from_millis(10));
    }
}
