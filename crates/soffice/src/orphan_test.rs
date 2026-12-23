use crate::*;
use gostd::os::TempDir;
use gostd::time::{MINUTE, SECOND};
use std::io::ErrorKind;
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixListener;
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

/// Turns helper_run into the child process of the orphan tests; its value
/// is the directory the child works in.
const HELPER_ENV: &str = "SOFFICE_ORPHAN_HELPER";

const TICK: Duration = Duration::from_millis(20);
const SECS: fn(u64) -> Duration = Duration::from_secs;

/// Not a test of its own: the orphan tests start the test binary again with
/// HELPER_ENV set, and in that child it calls run on the command its files
/// name and blocks there until the parent kills it.
#[test]
fn helper_run() {
    let Ok(dir) = std::env::var(HELPER_ENV) else {
        return;
    };
    let text = std::fs::read_to_string(format!("{dir}/args")).unwrap();
    let args: Vec<&str> = text.trim_end_matches('\n').split('\n').collect();
    std::fs::write(format!("{dir}/helper.pid"), std::process::id().to_string()).unwrap();
    let (out, r) = run(5 * MINUTE, &dir, args[0], &args[1..]);
    panic!(
        "run returned before the parent killed the helper: {:?}, {r:?}",
        String::from_utf8_lossy(&out)
    );
}

/// The test binary running helper_run, killed at the end of the test.
struct Helper(Child);

impl Helper {
    /// Starts the helper in dir, running args through run.
    fn start(dir: &TempDir, args: &[&str]) -> Helper {
        std::fs::write(format!("{}/args", dir.path()), args.join("\n") + "\n").unwrap();
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["orphan_test::helper_run", "--exact", "--nocapture"]);
        cmd.env(HELPER_ENV, dir.path())
            .stdin(Stdio::null())
            .stdout(Stdio::null());
        Helper(cmd.spawn().unwrap())
    }

    /// Kills the helper with SIGKILL, as a caller of run may be, and reaps
    /// it.
    fn kill(&mut self) {
        self.0.kill().unwrap();
        self.0.wait().unwrap();
    }
}

impl Drop for Helper {
    fn drop(&mut self) {
        drop(self.0.kill());
        drop(self.0.wait());
    }
}

/// Waits up to limit for file to hold a process id and returns it.
pub(crate) fn wait_pid(file: &str, limit: Duration) -> i64 {
    let deadline = Instant::now() + limit;
    loop {
        let text = std::fs::read_to_string(file).unwrap_or_default();
        if let Ok(pid @ 1..) = text.trim().parse() {
            return pid;
        }
        assert!(
            Instant::now() < deadline,
            "no process id in {file} after {limit:?}"
        );
        std::thread::sleep(TICK);
    }
}

/// Runs the shell's kill with signal on pid (a group when negative) and
/// reports whether it reached a process.
fn kill(signal: &str, pid: i64) -> bool {
    let script = "kill -s \"$1\" -- \"$2\" 2>/dev/null";
    Command::new("/bin/sh")
        .args(["-c", script, "kill", signal, &pid.to_string()])
        .status()
        .unwrap()
        .success()
}

/// Reports whether the process (pid > 0) or process group (pid < 0) has no
/// live member left, waiting up to limit for it to go; one still there is
/// killed.
pub(crate) fn gone(pid: i64, limit: Duration) -> bool {
    let deadline = Instant::now() + limit;
    while kill("0", pid) {
        if Instant::now() > deadline {
            kill("KILL", pid);
            return false;
        }
        std::thread::sleep(TICK);
    }
    true
}

/// Writes an executable fake soffice in dir.
fn fake(dir: &TempDir, script: &str) -> String {
    let path = format!("{}/fake-soffice", dir.path());
    std::fs::write(&path, script).unwrap();
    std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o700)).unwrap();
    path
}

/// Reports whether something is at path, a link or a socket included.
fn there(path: &str) -> bool {
    match std::fs::symlink_metadata(path) {
        Ok(_) => true,
        Err(e) => {
            assert_eq!(e.kind(), ErrorKind::NotFound, "{path}");
            false
        }
    }
}

/// When the process that called run is killed with SIGKILL, the command it
/// started and the command's own child (as soffice starts soffice.bin) are
/// gone within seconds, not left as orphans of init.
#[test]
fn test_run_dies_with_parent() {
    let dir = gostd::os::mkdir_temp("orphan-").unwrap();
    let fake = fake(
        &dir,
        "#!/bin/sh\nsleep 300 &\necho $! > child.pid\necho $$ > cmd.pid\nwait\n",
    );
    let mut child = Helper::start(&dir, &[&fake]);
    let pids = ["cmd.pid", "child.pid"].map(|f| wait_pid(&format!("{}/{f}", dir.path()), SECS(10)));
    child.kill();
    for pid in pids {
        assert!(
            gone(pid, SECS(5)),
            "process {pid} outlived the killed caller of run"
        );
    }
}

/// The OSL pipe socket a LibreOffice of the run left behind (soffice killed
/// by the timeout cannot remove it) is removed before run returns. The fake
/// soffice cannot make a socket, so the test makes a stale one at the run's
/// pipe path while the fake runs.
#[test]
fn test_run_removes_stale_pipe_on_timeout() {
    let dir = gostd::os::mkdir_temp("orphan-").unwrap();
    let fake = fake(
        &dir,
        "#!/bin/sh\necho $$ > \"$(dirname \"$0\")/cmd.pid\"\nexec sleep 300\n",
    );
    let install = format!("file://{}/profile", dir.path());
    let sock = &pipe_paths(&install)[0];
    std::thread::scope(|s| {
        let running = s.spawn(|| {
            let (_, r) = run(
                3 * SECOND,
                dir.path(),
                &fake,
                &[&format!("-env:UserInstallation={install}"), "--headless"],
            );
            r.unwrap_err().to_string()
        });
        wait_pid(&format!("{}/cmd.pid", dir.path()), SECS(10));
        // A socket whose listener is gone, as a killed LibreOffice leaves it.
        drop(UnixListener::bind(sock).unwrap());
        assert!(there(sock));
        assert_eq!(
            running.join().unwrap(),
            "timed out after 3s: context deadline exceeded"
        );
    });
    assert!(
        !there(sock),
        "stale pipe {sock} left behind after the timeout"
    );
}

/// A pipe that has a listener when run starts belongs to another
/// LibreOffice using the same profile, and run leaves it alone: neither
/// run's own cleanup nor the watchdog when the caller of run is killed
/// removes it.
#[test]
fn test_run_keeps_live_pipe() {
    let dir = gostd::os::mkdir_temp("orphan-").unwrap();
    let install = format!("file://{}/profile", dir.path());
    let flag = format!("-env:UserInstallation={install}");
    let sock = &pipe_paths(&install)[0];
    let listener = UnixListener::bind(sock).unwrap();
    let (_, r) = run(5 * SECOND, dir.path(), "/bin/sh", &["-c", "exit 0", &flag]);
    assert!(r.is_ok(), "{r:?}");
    assert!(there(sock), "live pipe removed by run");
    let fake = fake(&dir, "#!/bin/sh\necho $$ > cmd.pid\nexec sleep 300\n");
    let mut child = Helper::start(&dir, &[&fake, &flag]);
    let cmd = wait_pid(&format!("{}/cmd.pid", dir.path()), SECS(10));
    child.kill();
    assert!(
        gone(cmd, SECS(5)),
        "process {cmd} outlived the killed caller of run"
    );
    let kept = there(sock);
    drop(listener);
    drop(std::fs::remove_file(sock));
    assert!(kept, "live pipe removed by the watchdog");
}

/// The watchdog shell execs the command, so the command is the direct child
/// of the caller (signals and the timeout's kill reach it, not a shell in
/// between).
#[test]
fn test_run_execs_command() {
    let (out, r) = run(5 * SECOND, "", "/bin/sh", &["-c", "echo $PPID"]);
    assert!(r.is_ok(), "{r:?}");
    assert_eq!(
        String::from_utf8(out).unwrap().trim(),
        std::process::id().to_string()
    );
}

/// The OSL pipe of a profile is named as LibreOffice names it: the expected
/// name was seen in /tmp while a LibreOffice 26.2 soffice --convert-to ran
/// with that profile.
#[test]
fn test_pipe_name() {
    let got = pipe_name("file:///private/tmp/dd-soffice-pipe-probe/profile").unwrap();
    let id = Command::new("id").arg("-ru").output().unwrap().stdout;
    let id = String::from_utf8(id).unwrap();
    assert_eq!(
        got,
        format!(
            "OSL_PIPE_{}_SingleOfficeIPC_ee63e8f7733941b74e7df7ad7b75cbe2",
            id.trim()
        )
    );
}

/// A real LibreOffice conversion whose caller is killed with SIGKILL leaves
/// no process of its group and no OSL pipe behind. It does nothing when
/// LibreOffice is absent.
#[test]
fn test_real_soffice_dies_with_parent() {
    let bin = find(
        &std::env::var("DD_SOFFICE").unwrap_or_default(),
        "soffice",
        DEFAULT_PATHS,
    );
    if bin.is_empty() {
        eprintln!("skipped: LibreOffice not found (DD_SOFFICE, PATH, DEFAULT_PATHS)");
        return;
    }
    let dir = gostd::os::mkdir_temp("orphan-").unwrap();
    let src = format!("{}/in.txt", dir.path());
    std::fs::write(&src, "orphan test line\n".repeat(200_000)).unwrap();
    let install = format!("file://{}/profile", dir.path());
    let (flag, out) = (
        format!("-env:UserInstallation={install}"),
        format!("{}/out", dir.path()),
    );
    let options = [
        "--headless",
        "--norestore",
        "--nologo",
        "--nodefault",
        "--nolockcheck",
    ];
    let args = [
        &[bin.as_str(), &flag][..],
        &options,
        &["--convert-to", "pdf", "--outdir", &out, &src],
    ]
    .concat();
    let mut child = Helper::start(&dir, &args);
    let helper = wait_pid(&format!("{}/helper.pid", dir.path()), SECS(30));
    // The command is the helper's child; it leads its own process group.
    let group = until(SECS(30), || child_of(helper)).expect("soffice did not start");
    // Wait for LibreOffice to make its pipe, so the kill leaves a stale one.
    let pipes = pipe_paths(&install);
    until(SECS(30), || pipes.iter().find(|p| there(p)))
        .unwrap_or_else(|| panic!("LibreOffice made none of {pipes:?}"));
    assert!(
        child.0.try_wait().unwrap().is_none(),
        "the helper exited before the kill"
    );
    child.kill();
    assert!(
        gone(-group, SECS(10)),
        "process group {group} of soffice outlived the killed caller of run"
    );
    for p in &pipes {
        assert!(!there(p), "OSL pipe {p} left behind");
    }
}

/// Calls f until it returns a value, for up to limit.
fn until<T>(limit: Duration, f: impl Fn() -> Option<T>) -> Option<T> {
    let deadline = Instant::now() + limit;
    loop {
        let v = f();
        if v.is_some() || Instant::now() > deadline {
            return v;
        }
        std::thread::sleep(TICK);
    }
}

/// Returns the process id of a child of parent, None when it has none yet.
fn child_of(parent: i64) -> Option<i64> {
    let out = Command::new("ps")
        .args(["-A", "-o", "pid=,ppid="])
        .output()
        .unwrap();
    String::from_utf8(out.stdout)
        .unwrap()
        .lines()
        .find_map(|line| {
            let mut f = line.split_whitespace().filter_map(|n| n.parse().ok());
            let pid = f.next()?;
            (f.next()? == parent).then_some(pid)
        })
}

/// The watchdog execs the command, so run reports the command's own exit
/// status and output.
#[test]
fn test_run_keeps_exit_status() {
    let (out, r) = run(5 * SECOND, "", "/bin/sh", &["-c", "echo out; exit 3"]);
    let e = r.unwrap_err();
    assert_eq!(e.with_as(|x: &ExitError| x.0.code()), Some(Some(3)));
    assert_eq!(
        (e.to_string(), out),
        ("exit status 3".to_string(), b"out\n".to_vec())
    );
    let (_, r) = run(5 * SECOND, "", "/bin/sh", &["-c", "kill -KILL $$"]);
    assert_eq!(r.unwrap_err().to_string(), "signal: killed");
    let (_, r) = run(5 * SECOND, "", "no-such-binary-soffice-test", &[]);
    assert!(r.unwrap_err().is(&gostd::os::err_not_found()));
}
