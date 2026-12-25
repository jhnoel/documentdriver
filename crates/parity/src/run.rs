//! Running one case in a directory of its own.

use crate::*;
use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long a case may run.
pub const TIMEOUT: Duration = Duration::from_secs(20);
/// How long one that starts LibreOffice may run.
pub const SOFFICE_TIMEOUT: Duration = Duration::from_secs(120);

/// Where LibreOffice is, when it is installed.
pub fn find_soffice() -> Option<PathBuf> {
    [
        "/usr/bin/soffice",
        "/usr/local/bin/soffice",
        "/opt/homebrew/bin/soffice",
        "/Applications/LibreOffice.app/Contents/MacOS/soffice",
    ]
    .iter()
    .map(PathBuf::from)
    .find(|p| p.is_file())
}

/// A command for the binary with the fixed environment every case runs in.
/// Without `soffice`, LibreOffice is out of reach.
pub fn command(bin: &Path, tmp: &Path, soffice: bool) -> Command {
    let mut cmd = Command::new(bin);
    cmd.env_clear()
        .env("HOME", tmp)
        .env("TMPDIR", tmp)
        .env("TZ", "UTC")
        .env("LC_ALL", "C.UTF-8");
    if soffice {
        cmd.env("PATH", "/usr/bin:/bin:/usr/local/bin");
    } else {
        cmd.env("PATH", "/nonexistent")
            .env("DD_SOFFICE", "/nonexistent/soffice");
    }
    cmd
}

/// Every file below `dir`, by relative name.
fn files(dir: &Path) -> io::Result<BTreeMap<String, Vec<u8>>> {
    let mut out = BTreeMap::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        for e in fs::read_dir(&d)? {
            let p = e?.path();
            if p.is_dir() {
                stack.push(p);
            } else {
                let name = p
                    .strip_prefix(dir)
                    .unwrap_or(&p)
                    .to_string_lossy()
                    .into_owned();
                out.insert(name, fs::read(&p)?);
            }
        }
    }
    Ok(out)
}

/// `text` with `new` for every `old`.
pub(crate) fn replace(text: &[u8], old: &[u8], new: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(text.len());
    let mut at = 0;
    while at < text.len() {
        if text[at..].starts_with(old) {
            out.extend_from_slice(new);
            at += old.len();
        } else {
            out.push(text[at]);
            at += 1;
        }
    }
    out
}

/// What a run left behind.
pub struct Played {
    /// Its exit code, or None when a signal ended it.
    pub exit: Option<i32>,
    /// The streams, with the directories of the run written as `{WORK}` and
    /// `{TMP}`.
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
    /// Every file in its directory afterwards.
    pub files: BTreeMap<String, Vec<u8>>,
}

/// Runs the case below `scratch` (a directory of the caller's, emptied
/// first); None when it takes too long.
pub fn play(bin: &Path, store: &Store, c: &Case, scratch: &Path) -> io::Result<Option<Played>> {
    if scratch.exists() {
        fs::remove_dir_all(scratch)?;
    }
    let (work, tmp) = (scratch.join("work"), scratch.join("tmp"));
    fs::create_dir_all(&work)?;
    fs::create_dir_all(&tmp)?;
    store.stage(c, &work)?;
    let (out, err) = (scratch.join("stdout"), scratch.join("stderr"));
    let stdin = match &c.stdin {
        Some(h) => Stdio::from(File::open(store.blob_path(h))?),
        None => Stdio::null(),
    };
    let mut child = command(bin, &tmp, c.soffice)
        .args(&c.args)
        .current_dir(&work)
        .stdin(stdin)
        .stdout(File::create(&out)?)
        .stderr(File::create(&err)?)
        .spawn()?;
    let limit = limit(c);
    let start = Instant::now();
    let mut nap = Duration::from_micros(200);
    let status = loop {
        if let Some(s) = child.try_wait()? {
            break s;
        }
        if start.elapsed() > limit {
            child.kill()?;
            child.wait()?;
            return Ok(None);
        }
        std::thread::sleep(nap);
        nap = (nap * 2).min(Duration::from_millis(5));
    };
    // As the recorder writes the directories.
    let path = |p: &Path| p.as_os_str().as_encoded_bytes().to_vec();
    let (work_path, tmp_path) = (path(&work), path(&tmp));
    let clean = |b: Vec<u8>| replace(&replace(&b, &work_path, b"{WORK}"), &tmp_path, b"{TMP}");
    Ok(Some(Played {
        exit: status.code(),
        stdout: clean(fs::read(&out)?),
        stderr: clean(fs::read(&err)?),
        files: files(&work)?,
    }))
}

/// How long a case may run.
fn limit(c: &Case) -> Duration {
    if c.soffice { SOFFICE_TIMEOUT } else { TIMEOUT }
}

/// Runs a case (see play) and returns the differences from what was
/// recorded; none is a pass.
pub fn run_case(bin: &Path, store: &Store, c: &Case, scratch: &Path) -> io::Result<Vec<String>> {
    match play(bin, store, c, scratch)? {
        Some(p) => compare(store, c, &p),
        None => Ok(vec![format!("timeout after {} s", limit(c).as_secs())]),
    }
}

/// The differences of a run from what was recorded.
pub fn compare(store: &Store, c: &Case, p: &Played) -> io::Result<Vec<String>> {
    let mut diffs = Vec::new();
    match p.exit {
        Some(code) if code == c.exit => {}
        Some(code) => diffs.push(format!("exit code: got {code}, want {}", c.exit)),
        None => diffs.push(format!("killed, want exit code {}", c.exit)),
    }
    for (name, got, want) in [
        ("stdout", &p.stdout, &c.stdout),
        ("stderr", &p.stderr, &c.stderr),
    ] {
        let want = c.spelled(store.blob(want)?);
        if *got != want {
            diffs.push(format!("{name}: {}", diff_text(got, &want)));
        }
    }
    let got = &p.files;
    for (name, hash) in &c.outputs {
        match (got.get(name), store.blob(hash)) {
            (None, _) => diffs.push(format!("{name}: not written")),
            (Some(g), Ok(w)) if *g != w => diffs.push(format!("{name}: {}", diff_file(g, &w))),
            (Some(g), Err(_)) if sha256_hex(g) != *hash => {
                diffs.push(format!("{name}: content differs (sha256 {}, want {hash}; the expected bytes are not in this store)", sha256_hex(g)));
            }
            _ => {}
        }
    }
    for (name, g) in got {
        if c.outputs.iter().any(|(n, _)| n == name) {
            continue;
        }
        match c.inputs.iter().find(|(n, _)| n == name) {
            None => diffs.push(format!(
                "{name}: written ({} bytes), want no such file",
                g.len()
            )),
            Some((_, h)) if store.blob(h)? != *g => {
                diffs.push(format!("{name}: the input was changed"))
            }
            _ => {}
        }
    }
    for (name, _) in &c.inputs {
        if !got.contains_key(name) {
            diffs.push(format!("{name}: the input was removed"));
        }
    }
    Ok(diffs)
}
