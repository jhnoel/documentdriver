//! Names that are not UTF-8. Go's strings hold any bytes, so its program
//! opens and writes a file under the exact name it was given. Here an
//! argument or a path from the system with such bytes becomes a string in
//! which a stand-in takes the place of each of them; [`path`] gives the
//! bytes back, and what is shown shows what Go does.
use std::borrow::Cow;
use std::ffi::{OsStr, OsString};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{PoisonError, RwLock};

/// The stand-in of byte b (0x80 to 0xFF) is the character FIRST + b: the
/// last of the private use characters.
const FIRST: u32 = 0x10_FF00;

/// Whether RUNS holds anything: almost no run of the program has such a name.
static ANY: AtomicBool = AtomicBool::new(false);

/// The runs of stand-ins made so far. Only these stand for bytes: the same
/// characters in a document are themselves.
static RUNS: RwLock<Vec<String>> = RwLock::new(Vec::new());

/// Reports whether c may be a stand-in.
fn stands_in(c: char) -> bool {
    c as u32 >= FIRST + 0x80
}

/// The program's arguments, without its own name.
pub fn args() -> Vec<String> {
    let all: Vec<OsString> = std::env::args_os().skip(1).collect();
    // One name with stand-ins gives them to the characters that look like
    // them in every other, so that no two arguments come out equal.
    let any = all.iter().any(|a| a.to_str().is_none());
    all.iter().map(|a| keep(a, any)).collect()
}

/// A path or variable the system gave, as a string.
pub fn text(s: &OsStr) -> String {
    keep(s, ANY.load(Ordering::Acquire))
}

/// Returns s with stand-ins for its bytes that are not UTF-8 and, when all,
/// for the bytes of characters that look like stand-ins.
#[cfg(any(unix, target_os = "wasi"))]
fn keep(s: &OsStr, all: bool) -> String {
    #[cfg(unix)]
    use std::os::unix::ffi::OsStrExt;
    #[cfg(target_os = "wasi")]
    use std::os::wasi::ffi::OsStrExt;
    if let Some(s) = s.to_str()
        && !(all && s.contains(stands_in))
    {
        return s.to_string();
    }
    from_bytes(s.as_bytes())
}

/// Returns s; names here are not bytes, so U+FFFD takes the place of what is
/// not Unicode.
#[cfg(not(any(unix, target_os = "wasi")))]
fn keep(s: &OsStr, _: bool) -> String {
    s.to_string_lossy().into_owned()
}

/// Returns b as a string with stand-ins, and notes them.
#[cfg_attr(
    not(any(unix, target_os = "wasi")),
    expect(dead_code, reason = "names are not bytes there")
)]
fn from_bytes(b: &[u8]) -> String {
    let mut out = String::with_capacity(b.len());
    let stand = |bytes: &[u8], out: &mut String| {
        out.extend(
            bytes
                .iter()
                .filter_map(|&b| char::from_u32(FIRST + u32::from(b))),
        )
    };
    for chunk in b.utf8_chunks() {
        for c in chunk.valid().chars() {
            if stands_in(c) {
                stand(c.encode_utf8(&mut [0; 4]).as_bytes(), &mut out);
            } else {
                out.push(c);
            }
        }
        stand(chunk.invalid(), &mut out);
    }
    let mut runs = RUNS.write().unwrap_or_else(PoisonError::into_inner);
    runs.extend(
        out.split(|c| !stands_in(c))
            .filter(|r| !r.is_empty())
            .map(String::from),
    );
    ANY.store(true, Ordering::Release);
    out
}

/// The bytes s stands for: its own, but for the stand-ins made here.
pub fn bytes(s: &str) -> Cow<'_, [u8]> {
    if !ANY.load(Ordering::Acquire) || !s.contains(stands_in) {
        return Cow::Borrowed(s.as_bytes());
    }
    let runs = RUNS.read().unwrap_or_else(PoisonError::into_inner);
    let mut out = Vec::with_capacity(s.len());
    let mut rest = s;
    while let Some(at) = rest.find(stands_in) {
        out.extend_from_slice(&rest.as_bytes()[..at]);
        rest = &rest[at..];
        let (run, after) = rest.split_at(rest.find(|c| !stands_in(c)).unwrap_or(rest.len()));
        if runs.iter().any(|r| r.contains(run)) {
            out.extend(run.chars().map(|c| (c as u32 - FIRST) as u8));
        } else {
            out.extend_from_slice(run.as_bytes());
        }
        rest = after;
    }
    out.extend_from_slice(rest.as_bytes());
    Cow::Owned(out)
}

/// s as Go's JSON shows it: U+FFFD for each byte that is not UTF-8.
pub fn shown(s: &str) -> Cow<'_, str> {
    match bytes(s) {
        Cow::Borrowed(_) => Cow::Borrowed(s),
        Cow::Owned(b) => Cow::Owned(crate::unicode::utf8::lossy(&b)),
    }
}

/// The path s names. Every call of the file system on a path held as a
/// string takes it through this.
pub fn path<S: AsRef<str> + ?Sized>(s: &S) -> Cow<'_, Path> {
    let s = s.as_ref();
    match bytes(s) {
        Cow::Borrowed(_) => Cow::Borrowed(Path::new(s)),
        Cow::Owned(b) => Cow::Owned(from_vec(b)),
    }
}

/// The path of the bytes b.
#[cfg(any(unix, target_os = "wasi"))]
fn from_vec(b: Vec<u8>) -> std::path::PathBuf {
    #[cfg(unix)]
    use std::os::unix::ffi::OsStringExt;
    #[cfg(target_os = "wasi")]
    use std::os::wasi::ffi::OsStringExt;
    OsString::from_vec(b).into()
}

/// The path of the bytes b, which hold no stand-in here.
#[cfg(not(any(unix, target_os = "wasi")))]
fn from_vec(b: Vec<u8>) -> std::path::PathBuf {
    crate::unicode::utf8::lossy(&b).into()
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;
    use std::os::unix::ffi::OsStrExt;

    /// Names come back byte for byte, parts of a path too, two names that
    /// look alike stay two, and a stand-in nothing stands for is itself.
    #[test]
    fn names() {
        let plain = "p/\u{10FFAB}x";
        assert_eq!(text(OsStr::new(plain)), plain);
        let names: [&[u8]; 6] = [
            b"a\xff/b\xc3.docx",
            b"a\xfe/b\xc3.docx",
            b"\xed\xa0\x80",
            "a\u{fffd}".as_bytes(),
            b"\xe2\x82",
            "\u{10FFFF}".as_bytes(),
        ];
        let kept = names.map(|n| (n, text(OsStr::from_bytes(n))));
        for (n, s) in &kept {
            assert_eq!(path(s).as_os_str().as_bytes(), *n);
            assert_eq!(shown(s), crate::unicode::utf8::lossy(n));
        }
        let all: std::collections::HashSet<_> = kept.iter().map(|(_, s)| s).collect();
        assert_eq!(all.len(), names.len());
        let first = &kept[0].1;
        let joined = format!(
            "{}/.{}.tmp",
            crate::path::dir(first),
            crate::path::base(first)
        );
        assert_eq!(
            path(&joined).as_os_str().as_bytes(),
            b"a\xff/.b\xc3.docx.tmp"
        );
        // Not a run any name has.
        assert_eq!(shown("\u{10FFAB}x"), "\u{10FFAB}x");
        assert_eq!(crate::strconv::quote(first), r#""a\xff/b\xc3.docx""#);
        assert_eq!(
            crate::json::to_string(first.as_str()).unwrap(),
            "\"a\u{fffd}/b\u{fffd}.docx\""
        );
    }
}
