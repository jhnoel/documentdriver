//! What Go's `os` package gave this format's packages.
use gostd::Result;
use gostd::errors::path_error;
use std::fs::{File, OpenOptions};
use std::io::{self, Read};

/// Go's `os.ReadFile`.
pub fn read_file(path: &str) -> Result<Vec<u8>> {
    let mut f = File::open(path).map_err(|e| path_error("open", path, e))?;
    let mut b = Vec::new();
    f.read_to_end(&mut b).map_err(|e| path_error("read", path, e))?;
    Ok(b)
}

/// Go's `os.CreateTemp`: a new file in dir (the default temporary
/// directory when ""), named prefix, a random number and suffix, readable
/// by its owner only; and its path.
pub fn create_temp(dir: &str, prefix: &str, suffix: &str) -> Result<(File, String)> {
    let mut start = if dir.is_empty() { std::env::temp_dir().to_string_lossy().into_owned() } else { dir.to_string() };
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
        gostd::rand::fill(&mut n)?;
        let name = format!("{start}{}{suffix}", u32::from_le_bytes(n));
        match opts.open(&name) {
            Ok(f) => return Ok((f, name)),
            Err(e) if e.kind() == io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(path_error("open", &name, e)),
        }
    }
    let exists = io::Error::new(io::ErrorKind::AlreadyExists, "file already exists");
    Err(path_error("createtemp", &format!("{start}*{suffix}"), exists))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A temporary file is new, holds the prefix and suffix, and a missing
    /// directory or file is Go's path error.
    #[test]
    fn files() {
        let (f, name) = create_temp("", "vsdx-files-", ".vsdx").unwrap();
        drop(f);
        let (_, other) = create_temp("", "vsdx-files-", ".vsdx").unwrap();
        assert_ne!(name, other);
        assert!(name.contains("vsdx-files-") && name.ends_with(".vsdx"), "{name}");
        std::fs::write(&name, "x").unwrap();
        assert_eq!(read_file(&name).unwrap(), b"x");
        std::fs::remove_file(&name).unwrap();
        std::fs::remove_file(&other).unwrap();
        let e = read_file(&name).unwrap_err().to_string();
        assert_eq!(e, format!("open {name}: no such file or directory"));
        assert!(create_temp(&name, "a", "").unwrap_err().to_string().starts_with(&format!("open {name}")));
    }
}
