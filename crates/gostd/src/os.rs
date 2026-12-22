//! Port of the parts of Go's `os` and `os/exec` the program uses and std
//! lacks: temporary directories, and finding a program on PATH.
use crate::errors::{self, Error, Result};
use std::fs::{File, OpenOptions};
use std::io::{self, Read};

mod name;
pub use name::{args, bytes, path, shown, text};

crate::sentinel! {
    /// `exec.ErrNotFound`: no executable file was found on PATH.
    pub fn err_not_found = "executable file not found in $PATH"
}

/// `os.TempDir`: `$TMPDIR`, or `/tmp`.
pub fn temp_dir() -> String {
    // std's own function panics on WASI.
    #[cfg(target_os = "wasi")]
    let dir = std::env::var_os("TMPDIR")
        .filter(|d| !d.is_empty())
        .unwrap_or_else(|| "/tmp".into());
    #[cfg(not(target_os = "wasi"))]
    let dir = std::env::temp_dir();
    text(dir.as_ref())
}

/// A temporary directory, removed with its contents when dropped (Go's
/// `defer os.RemoveAll(dir)`).
#[derive(Debug)]
pub struct TempDir(String);

impl TempDir {
    /// The directory's path.
    pub fn path(&self) -> &str {
        &self.0
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        // Best effort: what is left in the temporary directory is harmless.
        drop(std::fs::remove_dir_all(path(&self.0)));
    }
}

/// `os.MkdirTemp` in the default directory: a new directory only its owner
/// can use, named prefix and a random number.
pub fn mkdir_temp(prefix: &str) -> Result<TempDir> {
    let parent = temp_dir();
    let sep = if parent.ends_with(std::path::is_separator) {
        ""
    } else {
        std::path::MAIN_SEPARATOR_STR
    };
    let mut tries = 0;
    loop {
        let mut r = [0; 4];
        crate::rand::fill(&mut r)?;
        let name = format!("{prefix}{}", u32::from_le_bytes(r));
        let dir = format!("{}{sep}{name}", parent);
        #[cfg_attr(not(unix), allow(unused_mut))] // only Unix has a mode to set
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        match b.create(path(&dir)) {
            Ok(()) => return Ok(TempDir(dir)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && tries < 10_000 => tries += 1,
            Err(e) => {
                if e.kind() == io::ErrorKind::NotFound
                    && let Err(s) = std::fs::metadata(path(&parent))
                    && s.kind() == io::ErrorKind::NotFound
                {
                    return Err(errors::path_error("stat", &parent, s));
                }
                return Err(errors::path_error("mkdir", &dir, e));
            }
        }
    }
}

/// `os.Open`, with its errors.
pub fn open(name: &str) -> Result<File> {
    // Go refuses a name with a NUL as the system call would; std has its own words.
    const EINVAL: i32 = 22;
    let opened = if name.contains('\0') {
        Err(io::Error::from_raw_os_error(EINVAL))
    } else {
        File::open(path(name))
    };
    opened.map_err(|e| errors::path_error("open", name, e))
}

/// `os.ReadFile`, with its errors.
pub fn read_file(name: &str) -> Result<Vec<u8>> {
    let mut b = Vec::new();
    open(name)?
        .read_to_end(&mut b)
        .map_err(|e| errors::path_error("read", name, e))?;
    Ok(b)
}

/// Go's `os.CreateTemp`: a new file in dir (the default temporary
/// directory when ""), named prefix, a random number and suffix, readable
/// by its owner only; and its path.
pub fn create_temp(dir: &str, prefix: &str, suffix: &str) -> Result<(File, String)> {
    let mut start = if dir.is_empty() {
        temp_dir()
    } else {
        dir.to_string()
    };
    if !start.ends_with(std::path::is_separator) {
        start.push(std::path::MAIN_SEPARATOR);
    }
    start += prefix;
    let mut opts = OpenOptions::new();
    opts.read(true).write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut opts, 0o600);
    for _ in 0..10000 {
        let mut n = [0; 4];
        crate::rand::fill(&mut n)?;
        let name = format!("{start}{}{suffix}", u32::from_le_bytes(n));
        match opts.open(path(&name)) {
            Ok(f) => return Ok((f, name)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(errors::path_error("open", &name, e)),
        }
    }
    let exists = io::Error::new(io::ErrorKind::AlreadyExists, "file already exists");
    Err(errors::path_error(
        "createtemp",
        &format!("{start}*{suffix}"),
        exists,
    ))
}

/// Go's `*exec.Error`: a program that cannot be found or run.
struct ExecError {
    name: String,
    err: Error,
}

impl errors::ErrorValue for ExecError {
    fn message(&self) -> String {
        format!("exec: {}: {}", crate::fmt::q(&self.name), self.err)
    }
    fn unwrap_errors(&self) -> Vec<Error> {
        vec![self.err.clone()]
    }
}

/// Reports whether `name` is a file with an execute permission. Go asks the
/// system whether this process may execute it, a call std does not have, so
/// a file only others may execute passes here and fails when it is run.
fn executable(name: &str) -> Result<()> {
    let st = std::fs::metadata(path(name)).map_err(|e| errors::path_error("stat", name, e))?;
    if st.is_dir() {
        return Err(errors::new("is a directory"));
    }
    #[cfg(unix)]
    if std::os::unix::fs::PermissionsExt::mode(&st.permissions()) & 0o111 == 0 {
        return Err(errors::new("permission denied"));
    }
    Ok(())
}

/// `exec.LookPath`: `file` itself when it holds a slash, else the first
/// executable of that name on PATH. A match through a relative PATH entry
/// is refused, as Go does.
pub fn look_path(file: &str) -> Result<String> {
    let fail = |err: Error| {
        Error::of(ExecError {
            name: file.to_string(),
            err,
        })
    };
    if matches!(file, "" | "." | "..") {
        return Err(fail(err_not_found()));
    }
    if file.contains('/') {
        return executable(file).map(|()| file.to_string()).map_err(fail);
    }
    let dirs = text(&std::env::var_os("PATH").unwrap_or_default());
    for dir in dirs.split(':').filter(|_| !dirs.is_empty()) {
        let dir = if dir.is_empty() { "." } else { dir };
        let p = crate::path::join(&[dir, file]);
        if executable(&p).is_ok() {
            if !crate::path::is_abs(&p) {
                return Err(fail(errors::new(
                    "cannot run executable found relative to current directory",
                )));
            }
            return Ok(p);
        }
    }
    Err(fail(err_not_found()))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    #[test]
    fn temp_dirs_are_new_and_removed() {
        let (a, b) = (mkdir_temp("t-").unwrap(), mkdir_temp("t-").unwrap());
        assert_ne!(a.path(), b.path());
        std::fs::write(format!("{}/f", a.path()), "x").unwrap();
        let path = a.path().to_string();
        drop(a);
        assert!(!Path::new(&path).exists());
        assert!(Path::new(b.path()).is_dir());
    }

    #[test]
    fn look_path_errors_are_worded_as_gos() {
        let e = look_path("no-such-program-here").unwrap_err();
        assert_eq!(
            e.to_string(),
            "exec: \"no-such-program-here\": executable file not found in $PATH"
        );
        assert!(e.is(&err_not_found()));
        let e = look_path("/no/such").unwrap_err();
        assert_eq!(
            e.to_string(),
            "exec: \"/no/such\": stat /no/such: no such file or directory"
        );
        #[cfg(unix)]
        assert!(look_path("sh").unwrap().ends_with("/sh"));
    }

    /// A temporary file is new, holds the prefix and suffix, and a missing
    /// directory or file is Go's path error.
    #[test]
    fn files() {
        let (f, name) = create_temp("", "os-files-", ".bin").unwrap();
        drop(f);
        let (_, other) = create_temp("", "os-files-", ".bin").unwrap();
        assert_ne!(name, other);
        assert!(
            name.contains("os-files-") && name.ends_with(".bin"),
            "{name}"
        );
        std::fs::write(&name, "x").unwrap();
        assert_eq!(read_file(&name).unwrap(), b"x");
        std::fs::remove_file(&name).unwrap();
        std::fs::remove_file(&other).unwrap();
        let e = read_file(&name).unwrap_err().to_string();
        assert_eq!(e, format!("open {name}: no such file or directory"));
        assert!(
            create_temp(&name, "a", "")
                .unwrap_err()
                .to_string()
                .starts_with(&format!("open {name}"))
        );
    }
}
