use gostd::{Result, bail};
use std::io::Read;

/// readImageFile returns the content of the local file name, which must be
/// a regular file (or a link to one) of at most limit bytes. The kind is
/// checked before the file is opened, since opening a pipe waits for its
/// writer, and the limit holds for the bytes read, whatever size the file
/// system states. A folder gives the file system's own error.
pub(crate) fn read_image_file(name: &str, limit: u64) -> Result<Vec<u8>> {
    if let Ok(st) = std::fs::metadata(gostd::os::path(name))
        && !st.is_dir()
    {
        if !st.is_file() {
            bail!("{name} is not a regular file");
        }
        if st.len() > limit {
            bail!("{name} holds more than {limit} bytes");
        }
    }
    let mut b = Vec::new();
    gostd::os::open(name)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut b)
        .map_err(|e| gostd::errors::path_error("read", name, e))?;
    if b.len() as u64 > limit {
        bail!("{name} holds more than {limit} bytes");
    }
    Ok(b)
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    /// A regular file within the limit is read, through a link too; a
    /// device, a folder and a file over the limit are refused.
    #[test]
    fn reads_regular_files_within_the_limit() {
        let tmp = gostd::os::mkdir_temp("image").unwrap();
        let dir = tmp.path();
        let (file, link) = (format!("{dir}/a"), format!("{dir}/l"));
        std::fs::write(&file, "12345").unwrap();
        std::os::unix::fs::symlink(&file, &link).unwrap();
        for (name, limit, want) in [
            (&*file, 5, Ok("12345")),
            (&link, 5, Ok("12345")),
            (&file, 4, Err("a holds more than 4 bytes")),
            (&link, 4, Err("l holds more than 4 bytes")),
            ("/dev/null", 5, Err("/dev/null is not a regular file")),
            (dir, 5, Err("is a directory")),
            (&format!("{dir}/no"), 5, Err("no such file or directory")),
        ] {
            match (read_image_file(name, limit), want) {
                (Ok(b), Ok(want)) => assert_eq!(b, want.as_bytes(), "{name}"),
                (Err(e), Err(want)) => assert!(e.to_string().ends_with(want), "{name}: {e}"),
                (got, _) => panic!("{name}, {limit}: {got:?}, want {want:?}"),
            }
        }
    }
}
