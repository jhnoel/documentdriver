//! Private copies, snapshots and the parts of a package.
use gostd::Result;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, SystemTime};

/// TempDir is a new directory of its own, removed with its contents when
/// dropped.
pub struct TempDir(PathBuf);

impl TempDir {
    /// new makes the directory.
    #[allow(clippy::new_without_default)]
    pub fn new() -> TempDir {
        static N: AtomicUsize = AtomicUsize::new(0);
        loop {
            let dir = std::env::temp_dir().join(format!(
                "laws-{}-{}",
                std::process::id(),
                N.fetch_add(1, Ordering::Relaxed)
            ));
            match std::fs::create_dir(&dir) {
                Ok(()) => return TempDir(dir),
                // Left by an earlier process of this number that was stopped.
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
                Err(e) => panic!("a new temporary directory: {e}"),
            }
        }
    }

    /// path is the directory's path.
    pub fn path(&self) -> &Path {
        &self.0
    }

    /// file is the path of name in the directory.
    pub fn file(&self, name: &str) -> String {
        self.0
            .join(name)
            .to_str()
            .expect("a UTF-8 temporary path")
            .to_string()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // A directory that stays behind breaks no law.
        std::fs::remove_dir_all(&self.0).ok();
    }
}

/// Private is a copy of a document alone in a temporary directory.
pub struct Private {
    _dir: TempDir,
    /// path is the copy's path.
    pub path: String,
}

/// private copies the document at src into a new temporary directory of
/// its own, with an mtime two days old (so that a rewrite shows).
pub fn private(src: &str) -> Private {
    let b = std::fs::read(src).unwrap_or_else(|e| panic!("{src}: {e}"));
    let dir = TempDir::new();
    let path = dir.file(&format!("doc{}", ext(src)));
    let old = SystemTime::now() - Duration::from_secs(48 * 3600);
    State { b, modified: old }.restore(&path);
    Private { _dir: dir, path }
}

/// ext is the extension of path with its dot, "" for none.
pub(crate) fn ext(path: &str) -> String {
    Path::new(path)
        .extension()
        .map(|e| format!(".{}", e.to_string_lossy()))
        .unwrap_or_default()
}

/// State is a file's bytes and mtime.
pub struct State {
    b: Vec<u8>,
    modified: SystemTime,
}

/// snapshot captures the file's bytes and modification time for later
/// comparison.
pub fn snapshot(path: &str) -> State {
    let b = std::fs::read(path).unwrap_or_else(|e| panic!("{path}: {e}"));
    State {
        b,
        modified: modified(path).unwrap_or_else(|e| panic!("{path}: {e}")),
    }
}

/// modified is the mtime of the file at path.
fn modified(path: &str) -> std::io::Result<SystemTime> {
    std::fs::metadata(path)?.modified()
}

/// entries counts what the directory of path holds.
pub(crate) fn entries(path: &str) -> std::io::Result<usize> {
    Ok(std::fs::read_dir(Path::new(path).parent().expect("a file in a directory"))?.count())
}

impl State {
    /// same fails unless the file at path still has the state's bytes and
    /// mtime and its directory holds nothing else (no temporary file).
    pub fn same(&self, path: &str) -> std::result::Result<(), String> {
        let text = |e: std::io::Error| e.to_string();
        if std::fs::read(path).map_err(text)? != self.b {
            return Err("the file changed".into());
        }
        if modified(path).map_err(text)? != self.modified {
            return Err("the file's mtime changed".into());
        }
        match entries(path).map_err(text)? {
            1 => Ok(()),
            n => Err(format!("the directory holds {n} entries")),
        }
    }

    /// restore writes the state back to path.
    pub fn restore(&self, path: &str) {
        std::fs::write(path, &self.b).unwrap_or_else(|e| panic!("{path}: {e}"));
        let f = std::fs::File::options()
            .write(true)
            .open(path)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
        f.set_modified(self.modified)
            .unwrap_or_else(|e| panic!("{path}: {e}"));
    }
}

/// copy_file copies src to dst, for an apply or settle that changes
/// nothing and writes no output of its own.
pub fn copy_file(src: &str, dst: &str) -> Result<()> {
    std::fs::read(src)
        .and_then(|b| std::fs::write(dst, b))
        .map_err(|e| gostd::errorf!("{}: {}", src, e))
}

/// parts returns every part of the package at path, uncompressed, by
/// name.
pub fn parts(path: &str) -> Result<BTreeMap<String, Vec<u8>>> {
    let p = opc::open(path)?;
    p.names()
        .into_iter()
        .map(|n| Ok((n.clone(), p.part(&n)?.bytes()?)))
        .collect()
}

/// is_part reports whether a and b name one part.
pub(crate) fn is_part(a: &str, b: &str) -> bool {
    opc::part_key(a) == opc::part_key(b)
}

/// same_parts fails unless the packages at a and b have the same part
/// names and every part but except ("" for none; compared without case)
/// byte for byte, the core property modified aside: every save that
/// changes a document sets it.
pub fn same_parts(a: &str, b: &str, except: &str) -> std::result::Result<(), String> {
    let (pa, pb) = (
        parts(a).map_err(|e| e.to_string())?,
        parts(b).map_err(|e| e.to_string())?,
    );
    let mut errs = Vec::new();
    for (n, x) in &pa {
        match pb.get(n) {
            None => errs.push(format!("part {n} is gone")),
            Some(_) if !except.is_empty() && is_part(n, except) => {}
            Some(y) if x != y && !same_but_modified(x, y) => errs.push(format!("part {n} changed")),
            Some(_) => {}
        }
    }
    if pa.len() != pb.len() {
        errs.push(format!("part count {} -> {}", pa.len(), pb.len()));
    }
    join(errs)
}

/// same_but_modified reports whether a and b are core properties parts that
/// differ in their modified element only, or in having one.
fn same_but_modified(a: &[u8], b: &[u8]) -> bool {
    let rest = |b: &[u8]| -> Option<Vec<u8>> {
        let doc = ooxml_tree::parse(b).ok()?;
        let root = doc.root()?;
        if !root.is(ooxml_coreprops::NS_CORE, "coreProperties") {
            return None;
        }
        if let Some(m) = root.child(ooxml_coreprops::NSDC_TERMS, "modified") {
            m.remove().ok()?;
        }
        Some(doc.bytes())
    };
    rest(a).is_some_and(|a| rest(b) == Some(a))
}

/// join is the failures as one, none when there are none.
pub(crate) fn join(errs: Vec<String>) -> std::result::Result<(), String> {
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs.join("\n"))
    }
}
