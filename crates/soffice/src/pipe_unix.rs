use gostd::{Result, path};
use std::io::ErrorKind;
use std::os::unix::fs::FileTypeExt;
use std::os::unix::net::UnixStream;
use std::sync::{OnceLock, mpsc};
use std::time::Duration;

/// installFlag is the soffice argument prefix that names the run's user
/// profile; LibreOffice's IPC pipe is named from its value.
pub(crate) const INSTALL_FLAG: &str = "-env:UserInstallation=";

/// pipeDirs are where LibreOffice's osl layer makes its pipe sockets: /tmp,
/// else /var/tmp (osl/unx/pipe.cxx, PIPEDEFAULTPATH and PIPEALTERNATEPATH).
pub(crate) static PIPE_DIRS: &[&str] = &["/tmp", "/var/tmp"];

/// Returns the real user id. std has no call for it: Linux shows it in
/// /proc, and elsewhere the system's id program prints it.
pub(crate) fn uid() -> Option<u32> {
    static UID: OnceLock<Option<u32>> = OnceLock::new();
    *UID.get_or_init(|| {
        let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
        let line = status.lines().find_map(|l| l.strip_prefix("Uid:"));
        if let Some(id) = line.and_then(|l| l.split_whitespace().next()?.parse().ok()) {
            return Some(id);
        }
        let out = std::process::Command::new("/usr/bin/id")
            .arg("-ru")
            .output()
            .ok()?;
        String::from_utf8(out.stdout).ok()?.trim().parse().ok()
    })
}

/// pipeName returns the name of the single-instance IPC pipe LibreOffice
/// makes for the user installation URL install: OSL_PIPE_<uid>_ then
/// SingleOfficeIPC_ and the MD5 of the URL's UTF-16LE code units, each
/// byte in hex without a leading zero (desktop/source/app/officeipcthread.cxx,
/// CreateMD5FromString). A test pins it to a name LibreOffice made. None
/// when the user id cannot be told.
pub(crate) fn pipe_name(install: &str) -> Option<String> {
    let mut b = Vec::with_capacity(2 * install.len());
    for u in install.encode_utf16() {
        b.extend_from_slice(&u.to_le_bytes());
    }
    let mut name = format!("OSL_PIPE_{}_SingleOfficeIPC_", uid()?);
    for c in gostd::hash::md5(&b) {
        name.push_str(&format!("{c:x}"));
    }
    Some(name)
}

/// pipePaths returns the paths the pipe of install may have: for the URL
/// as given and, for a file URL, with its directories' symbolic links
/// resolved (LibreOffice names the pipe after the resolved path: on macOS
/// a profile in the per-user temporary directory, under the /var symbolic
/// link, gets the pipe of its path under /private), each
/// in every directory of pipeDirs.
pub(crate) fn pipe_paths(install: &str) -> Vec<String> {
    let mut urls = vec![install.to_string()];
    let r = resolved_url(install);
    if !r.is_empty() && r != install {
        urls.push(r);
    }
    let names = urls.iter().filter_map(|u| pipe_name(u));
    names
        .flat_map(|name| PIPE_DIRS.iter().map(move |d| path::join(&[d, &name])))
        .collect()
}

/// resolvedURL returns the file URL install with the symbolic links of its
/// longest existing ancestor resolved, or "" when install is not a file
/// URL or cannot be resolved.
pub(crate) fn resolved_url(install: &str) -> String {
    let Some(p) = install
        .strip_prefix("file://")
        .and_then(|raw| gostd::url::path_unescape_bytes(raw).ok())
        .map(|b| gostd::os::text(std::os::unix::ffi::OsStrExt::from_bytes(b.as_slice())))
    else {
        return String::new();
    };
    if !path::is_abs(&p) {
        return String::new();
    }
    let mut p = path::clean(&p);
    let mut rest = String::new();
    loop {
        if let Ok(r) = std::fs::canonicalize(gostd::os::path(&p)) {
            return format!(
                "file://{}",
                path::join(&[&gostd::os::text(r.as_ref()), &rest])
            );
        }
        let parent = path::dir(&p);
        if parent == p {
            return String::new();
        }
        rest = path::join(&[path::base(&p), &rest]);
        p = parent;
    }
}

/// runPipes returns the pipe paths of the run with args: none when args
/// name no user installation or one whose value LibreOffice would expand
/// first (a $ variable). A path where a live LibreOffice already listens
/// belongs to another process with the same profile and is left out, so
/// the run never removes it; a stale one is removed now.
pub(crate) fn run_pipes(args: &[&str]) -> Result<Vec<String>> {
    let install = args
        .iter()
        .rev()
        .find_map(|a| a.strip_prefix(INSTALL_FLAG))
        .unwrap_or_default();
    if install.is_empty() || install.contains('$') {
        return Ok(Vec::new());
    }
    let mut own = Vec::new();
    for p in pipe_paths(install) {
        if live(&p) {
            continue;
        }
        remove_stale(&p)?;
        own.push(p);
    }
    Ok(own)
}

/// Reports whether path itself, not a link's target, is a socket.
fn is_socket(path: &str) -> bool {
    std::fs::symlink_metadata(gostd::os::path(path)).is_ok_and(|st| st.file_type().is_socket())
}

/// live reports whether path is a socket that accepts a connection.
pub(crate) fn live(path: &str) -> bool {
    if !is_socket(path) {
        return false;
    }
    // Connecting blocks while the listener's queue is full, and std has no
    // time limit for it, so it runs on a thread of its own.
    let (tx, rx) = mpsc::channel();
    let to = path.to_string();
    let connect = move || {
        // Nobody listens any more after the time limit.
        tx.send(UnixStream::connect(to).is_ok()).unwrap_or(());
    };
    if std::thread::Builder::new().spawn(connect).is_err() {
        return UnixStream::connect(path).is_ok();
    }
    rx.recv_timeout(Duration::from_secs(1)).unwrap_or(false)
}

/// removeStale removes path when it is a socket no process listens on.
/// Anything else at path (a file, a directory, a live socket) is left
/// alone.
pub(crate) fn remove_stale(path: &str) -> Result<()> {
    if !is_socket(path) || live(path) {
        return Ok(());
    }
    match std::fs::remove_file(gostd::os::path(path)) {
        Err(e) if e.kind() != ErrorKind::NotFound => {
            let e = gostd::errors::path_error("remove", path, e);
            Err(gostd::errorf!(wrap e; "remove stale LibreOffice pipe: {e}"))
        }
        _ => Ok(()),
    }
}
