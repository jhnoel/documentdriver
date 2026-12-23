use crate::orphan_test::{gone, wait_pid};
use crate::*;
use gostd::time::{MILLISECOND, SECOND};
use std::time::Duration;

/// A command that starts a background child (as soffice starts
/// soffice.bin) and then hangs is killed with its child when the timeout
/// passes.
#[test]
fn test_run_kills_child_on_timeout() {
    let dir = gostd::os::mkdir_temp("run-").unwrap();
    let file = format!("{}/child.pid", dir.path());
    let script = format!("sleep 30 & echo $! > {file}; wait");
    let (_, r) = run(200 * MILLISECOND, "", "/bin/sh", &["-c", &script]);
    let e = r.unwrap_err();
    assert!(e.is(&err_deadline_exceeded()), "{e}");
    assert_eq!(
        e.to_string(),
        "timed out after 200ms: context deadline exceeded"
    );
    let pid = wait_pid(&file, Duration::ZERO);
    assert!(
        gone(pid, Duration::from_secs(3)),
        "child {pid} outlived the timeout"
    );
}

/// A child left behind by a command that exits is killed too.
#[test]
fn test_run_reaps_child_on_success() {
    let dir = gostd::os::mkdir_temp("run-").unwrap();
    let file = format!("{}/child.pid", dir.path());
    let script = format!("sleep 30 >/dev/null 2>&1 & echo $! > {file}; echo done");
    let (out, r) = run(5 * SECOND, "", "/bin/sh", &["-c", &script]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(out, b"done\n");
    let pid = wait_pid(&file, Duration::ZERO);
    assert!(
        gone(pid, Duration::from_secs(3)),
        "child {pid} outlived the command"
    );
}

/// A command that succeeds while a child still holds its output open is
/// reported after the wait delay, with what it printed.
#[test]
fn test_run_wait_delay() {
    let (out, r) = run(
        20 * SECOND,
        "",
        "/bin/sh",
        &["-c", "echo out; sleep 30 & exit 0"],
    );
    assert_eq!(out, b"out\n");
    assert!(r.unwrap_err().is(&err_wait_delay()));
}

/// The command runs in dir with the null device as standard input, and
/// both its output streams are returned; one that closes them and runs on
/// is still waited for.
#[test]
fn test_run_streams() {
    let dir = gostd::os::mkdir_temp("run-").unwrap();
    let script = "cat; pwd; echo $PWD; echo err >&2; exec >&- 2>&-; sleep 0.3; echo x > end";
    let (out, r) = run(5 * SECOND, dir.path(), "/bin/sh", &["-c", script]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(
        String::from_utf8(out).unwrap(),
        format!("{0}\n{0}\nerr\n", dir.path())
    );
    assert!(std::fs::exists(format!("{}/end", dir.path())).unwrap());
}

/// Output larger than a pipe holds is all returned.
#[test]
fn test_run_large_output() {
    let (out, r) = run(
        20 * SECOND,
        "",
        "/bin/sh",
        &["-c", "head -c 3000000 /dev/zero"],
    );
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(out.len(), 3_000_000);
}
