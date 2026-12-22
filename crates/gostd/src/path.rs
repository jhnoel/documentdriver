//! Port of the parts of Go's `path` the program uses, and of
//! `path/filepath` for Unix, where the two agree on `/` separated paths.
use crate::{Result, bail, errors};

/// `path.Clean` (and `filepath.Clean`): the shortest equivalent path.
pub fn clean(path: &str) -> String {
    let rooted = path.starts_with('/');
    let mut out: Vec<&str> = Vec::new();
    for elem in path.split('/') {
        match elem {
            "" | "." => {}
            ".." if out.last().is_some_and(|&e| e != "..") => {
                out.pop();
            }
            ".." if rooted => {}
            _ => out.push(elem),
        }
    }
    let s = out.join("/");
    match (rooted, s.is_empty()) {
        (true, _) => format!("/{s}"),
        (false, true) => ".".to_string(),
        (false, false) => s,
    }
}

/// `path.Split`: everything up to the last slash, and the rest.
pub fn split(path: &str) -> (&str, &str) {
    path.split_at(path.rfind('/').map_or(0, |i| i + 1))
}

/// `path.Join`: empty elements are left out, the result is clean.
pub fn join(elems: &[&str]) -> String {
    let parts: Vec<&str> = elems.iter().copied().filter(|e| !e.is_empty()).collect();
    if parts.is_empty() {
        String::new()
    } else {
        clean(&parts.join("/"))
    }
}

/// `path.Ext`: from the last dot of the last element, or "".
pub fn ext(path: &str) -> &str {
    let file = split(path).1;
    file.rfind('.').map_or("", |i| &file[i..])
}

/// `path.Base`: the last element; "." for "", "/" for slashes only.
pub fn base(path: &str) -> &str {
    if path.is_empty() {
        return ".";
    }
    match split(path.trim_end_matches('/')).1 {
        "" => "/",
        b => b,
    }
}

/// `path.IsAbs`.
pub fn is_abs(path: &str) -> bool {
    path.starts_with('/')
}

/// `filepath.Split`: a file's directory, with its separator, and its name.
/// Windows separates with a backslash too, which a part's name never does.
pub fn split_file(path: &str) -> (&str, &str) {
    path.split_at(path.rfind(std::path::is_separator).map_or(0, |i| i + 1))
}

/// `path.Dir`: all but the last element, clean.
pub fn dir(path: &str) -> String {
    clean(split(path).0)
}

/// `filepath.Rel`: a path to `targ` from `base`, by their names alone.
pub fn rel(base: &str, targ: &str) -> Result<String> {
    let (b, t) = (clean(base), clean(targ));
    if b == t {
        return Ok(".".to_string());
    }
    let b = if b == "." { "" } else { b.as_str() };
    if is_abs(b) != is_abs(&t) {
        bail!("Rel: can't make {targ} relative to {base}");
    }
    let elems = |p: &str| {
        p.split('/')
            .filter(|e| !e.is_empty())
            .map(String::from)
            .collect::<Vec<_>>()
    };
    let (b, t) = (elems(b), elems(&t));
    let same = b.iter().zip(&t).take_while(|(x, y)| x == y).count();
    if b.get(same).is_some_and(|e| e == "..") {
        bail!("Rel: can't make {targ} relative to {base}");
    }
    let up = std::iter::repeat_n("..".to_string(), b.len() - same);
    Ok(clean(
        &up.chain(t[same..].iter().cloned())
            .collect::<Vec<_>>()
            .join("/"),
    ))
}

/// `filepath.Abs`.
pub fn abs(path: &str) -> Result<String> {
    if is_abs(path) {
        return Ok(clean(path));
    }
    let wd = std::env::current_dir()?;
    Ok(join(&[&crate::os::text(wd.as_ref()), path]))
}

/// `filepath.EvalSymlinks` of an absolute path.
pub fn eval_symlinks(path: &str) -> Result<String> {
    let p = std::fs::canonicalize(crate::os::path(path))
        .map_err(|e| errors::path_error("lstat", path, e))?;
    Ok(crate::os::text(p.as_ref()))
}

/// `filepath.ToSlash`: nothing to change on Unix.
pub fn to_slash(path: &str) -> String {
    path.to_string()
}

/// `path/filepath`: the same functions.
pub mod filepath {
    pub use super::{
        abs, base, clean, dir, eval_symlinks, ext, is_abs, join, rel, split, to_slash,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn split_file_splits_at_the_systems_separators() {
        assert_eq!(split_file("a/b.x"), ("a/", "b.x"));
        assert_eq!(split_file("b.x"), ("", "b.x"));
        #[cfg(windows)]
        assert_eq!(split_file("C:\\a/b\\c.x"), ("C:\\a/b\\", "c.x"));
        #[cfg(not(windows))]
        assert_eq!(split_file("a/b\\c.x"), ("a/", "b\\c.x"));
    }

    #[test]
    fn paths() {
        for (p, want) in [
            ("", "."),
            ("a//b/../c/.", "a/c"),
            ("/../a", "/a"),
            ("../../a", "../../a"),
            ("a/../..", ".."),
            ("/", "/"),
            ("//a/", "/a"),
        ] {
            assert_eq!(clean(p), want, "{p}");
        }
        assert_eq!(
            (join(&["", "a", "../b"]), join(&["", ""]), join(&["/", "x"])),
            ("b".into(), "".into(), "/x".into())
        );
        assert_eq!(
            (dir("/a/b.xml"), dir("a"), dir("/a/b/")),
            ("/a".into(), ".".into(), "/a/b".into())
        );
        assert_eq!(
            (
                base("a/b/"),
                base("//"),
                base(""),
                ext("a.b/c"),
                ext("x.tar.gz")
            ),
            ("b", "/", ".", "", ".gz")
        );
        assert_eq!(
            (rel("a/b", "a/c/d").unwrap(), rel("/", "/x").unwrap()),
            ("../c/d".into(), "x".into())
        );
        assert_eq!(rel("a", ".").unwrap(), "..");
        assert_eq!(
            rel("/a", "b").unwrap_err().to_string(),
            "Rel: can't make b relative to /a"
        );
    }
}
