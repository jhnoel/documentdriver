//! Port of the parts of Go's `os` and `os/exec` the program uses and std
//! lacks: temporary directories, and finding a program on PATH.
use crate::errors::{self, Error, Result};
use std::io;
use std::path::Path;

crate::sentinel! {
    /// `exec.ErrNotFound`: no executable file was found on PATH.
    pub fn err_not_found = "executable file not found in $PATH"
}

/// `os.TempDir`: `$TMPDIR`, or `/tmp`.
pub fn temp_dir() -> String {
    std::env::temp_dir().to_string_lossy().into_owned()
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
        drop(std::fs::remove_dir_all(&self.0));
    }
}

/// `os.MkdirTemp` in the default directory: a new directory only its owner
/// can use, named prefix and a random number.
pub fn mkdir_temp(prefix: &str) -> Result<TempDir> {
    let parent = temp_dir();
    let mut tries = 0;
    loop {
        let mut r = [0; 4];
        crate::rand::fill(&mut r)?;
        let name = format!("{prefix}{}", u32::from_le_bytes(r));
        let dir = Path::new(&parent).join(name).to_string_lossy().into_owned();
        let mut b = std::fs::DirBuilder::new();
        #[cfg(unix)]
        std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
        match b.create(&dir) {
            Ok(()) => return Ok(TempDir(dir)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists && tries < 10_000 => tries += 1,
            Err(e) => {
                if e.kind() == io::ErrorKind::NotFound
                    && let Err(s) = std::fs::metadata(&parent)
                    && s.kind() == io::ErrorKind::NotFound
                {
                    return Err(errors::path_error("stat", &parent, s));
                }
                return Err(errors::path_error("mkdir", &dir, e));
            }
        }
    }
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

/// Reports whether `path` is a file with an execute permission. Go asks the
/// system whether this process may execute it, a call std does not have, so
/// a file only others may execute passes here and fails when it is run.
fn executable(path: &str) -> Result<()> {
    let st = std::fs::metadata(path).map_err(|e| errors::path_error("stat", path, e))?;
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
    let fail = |err: Error| Error::of(ExecError { name: file.to_string(), err });
    if matches!(file, "" | "." | "..") {
        return Err(fail(err_not_found()));
    }
    if file.contains('/') {
        return executable(file).map(|()| file.to_string()).map_err(fail);
    }
    let path = std::env::var_os("PATH").unwrap_or_default();
    let path = path.to_string_lossy();
    for dir in path.split(':').filter(|_| !path.is_empty()) {
        let dir = if dir.is_empty() { "." } else { dir };
        let p = crate::path::join(&[dir, file]);
        if executable(&p).is_ok() {
            if !crate::path::is_abs(&p) {
                return Err(fail(errors::new("cannot run executable found relative to current directory")));
            }
            return Ok(p);
        }
    }
    Err(fail(err_not_found()))
}

#[cfg(test)]
mod tests {
    use super::*;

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
        assert_eq!(e.to_string(), "exec: \"no-such-program-here\": executable file not found in $PATH");
        assert!(e.is(&err_not_found()));
        let e = look_path("/no/such").unwrap_err();
        assert_eq!(e.to_string(), "exec: \"/no/such\": stat /no/such: no such file or directory");
        #[cfg(unix)]
        assert!(look_path("sh").unwrap().ends_with("/sh"));
    }
}
