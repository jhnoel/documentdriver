//! The files that go into the packages, and the notices they must carry.
use crate::Result;
use std::fs;
use std::path::{Path, PathBuf};

/// The program's name, on a command line and in the names of the packages
/// and files of a release.
pub const TOOL: &str = "documentdriver";

/// The program's formats, sorted.
pub const FORMATS: [&str; 4] = ["docx", "pptx", "vsdx", "xlsx"];

/// Every command some format has, and help, sorted: what may follow the
/// program's name when the format is left out. The Python package checks a
/// caller's strings against both lists.
pub const COMMANDS: [&str; 10] = [
    "apply", "create", "diff", "find", "help", "media", "read", "render", "validate", "xml",
];

/// The directory of the notices of what a Rust build contains; the names in
/// [`LICENSES`] that begin with rust/ are files of it, written by
/// tools/licenses.sh.
const NOTICES: &str = "packaging/licenses";

/// The directory of the fonts of the program.
pub const FONTS: &str = "crates/render_fonts/fonts";

/// The licence files every package carries, as their source and their name
/// in the package: the repository's license, the licences and provenance of
/// the fonts, and the notices of what a Rust build contains
/// ([`check_notices`]). A wheel has them in .dist-info/licenses, each named by
/// a License-File line (PEP 639), an npm package in licenses/.
pub const LICENSES: [(&str, &str); 20] = [
    ("LICENSE", "LICENSE"),
    ("crates/render_fonts/fonts/OFL.txt", "fonts/OFL.txt"),
    (
        "crates/render_fonts/fonts/LICENSE-DejaVu.txt",
        "fonts/LICENSE-DejaVu.txt",
    ),
    (
        "crates/render_fonts/fonts/PROVENANCE.md",
        "fonts/PROVENANCE.md",
    ),
    ("crates/gostd/LICENSE-GO", "go/LICENSE"),
    (
        "packaging/licenses/rust/1.100.1/COPYRIGHT-library.html",
        "rust/1.100.1/COPYRIGHT-library.html",
    ),
    (
        "packaging/licenses/rust/1.100.1/Unicode-3.0.txt",
        "rust/1.100.1/Unicode-3.0.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/addr2line-0.27.1.txt",
        "rust/1.100.1/addr2line-0.27.1.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/adler2-2.0.1.txt",
        "rust/1.100.1/adler2-2.0.1.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/compiler-builtins.txt",
        "rust/1.100.1/compiler-builtins.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/libunwind.txt",
        "rust/1.100.1/libunwind.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/memchr-2.8.3.txt",
        "rust/1.100.1/memchr-2.8.3.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/miniz_oxide-0.9.1.txt",
        "rust/1.100.1/miniz_oxide-0.9.1.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/musl.txt",
        "rust/1.100.1/musl.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/object-0.39.1.txt",
        "rust/1.100.1/object-0.39.1.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/wasi-libc-MIT.txt",
        "rust/1.100.1/wasi-libc-MIT.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/wasi-libc-cloudlibc.txt",
        "rust/1.100.1/wasi-libc-cloudlibc.txt",
    ),
    (
        "packaging/licenses/rust/1.100.1/wasi-libc.txt",
        "rust/1.100.1/wasi-libc.txt",
    ),
    (
        "packaging/licenses/rust/crates/adler2-2.0.1.txt",
        "rust/crates/adler2-2.0.1.txt",
    ),
    (
        "packaging/licenses/rust/crates/miniz_oxide-0.9.1.txt",
        "rust/crates/miniz_oxide-0.9.1.txt",
    ),
];

/// The SPDX expression of everything a package carries: the program
/// (Apache-2.0) and its fonts, Carlito and Liberation under the SIL Open
/// Font License 1.1 and DejaVu Sans under the Bitstream Vera licence and,
/// for its glyphs from the Arev fonts, the Arev licence, which has no SPDX
/// identifier (LicenseRef-Arev, PEP 639); DejaVu's own changes are public
/// domain. The rest is of the Rust builds: BSD-3-Clause for what follows
/// Go's library (crates/gostd), MIT for the crates and musl, and in the
/// standard library Zlib for foldhash, Unicode-3.0 for its character tables,
/// BSD-2-Clause for wasi-libc's cloudlibc, and LLVM's licence for libunwind
/// and the compiler's support functions.
pub const LICENSE_EXPRESSION: &str = "Apache-2.0 AND OFL-1.1 AND Bitstream-Vera AND LicenseRef-Arev AND MIT AND Zlib AND Unicode-3.0 AND BSD-2-Clause AND BSD-3-Clause AND Apache-2.0 WITH LLVM-exception";

/// The public source repository.
pub const PROJECT_URL: &str = "https://github.com/jhnoel/documentdriver";

/// The modification time of every entry of a package, in seconds since the
/// Unix epoch: 1980, the earliest a zip can record, so an archive depends on
/// its contents alone.
pub const ENTRY_TIME: u64 = 315_532_800;

/// One file of a package.
#[derive(Clone)]
pub struct File {
    /// The path inside the package, with slashes.
    pub name: String,
    pub data: Vec<u8>,
    /// The file is a program.
    pub exec: bool,
}

impl File {
    /// A file that is no program.
    pub fn new(name: impl Into<String>, data: impl Into<Vec<u8>>) -> File {
        File {
            name: name.into(),
            data: data.into(),
            exec: false,
        }
    }
    /// A program.
    pub fn program(name: impl Into<String>, data: impl Into<Vec<u8>>) -> File {
        File {
            exec: true,
            ..File::new(name, data)
        }
    }
}

/// Reports whether `name` is a relative path in its shortest form that stays
/// below where it starts.
pub fn is_clean(name: &str) -> bool {
    name.split('/').all(|part| !matches!(part, "" | "." | ".."))
}

/// The bytes of the file at `path`.
pub fn read(path: &Path) -> Result<Vec<u8>> {
    fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))
}

/// The text of the file at `path`.
fn read_text(path: &Path) -> Result<String> {
    fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))
}

/// Writes `data` to `path`, as a program anyone may run when `exec`.
pub fn write(path: &Path, data: &[u8], exec: bool) -> Result<()> {
    let failed = |e| format!("write {}: {e}", path.display());
    fs::write(path, data).map_err(failed)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = if exec { 0o755 } else { 0o644 };
        fs::set_permissions(path, fs::Permissions::from_mode(mode)).map_err(failed)?;
    }
    #[cfg(not(unix))]
    let _ = exec;
    Ok(())
}

/// The files below `dir`, sorted, by their path from it with slashes. Those
/// `skip` takes, given a file's or directory's own name, are left out.
pub fn walk(dir: &Path, skip: fn(&str) -> bool) -> Result<Vec<(String, PathBuf)>> {
    let mut found = Vec::new();
    let mut open = vec![(String::new(), dir.to_path_buf())];
    while let Some((prefix, dir)) = open.pop() {
        let failed = |e| format!("list {}: {e}", dir.display());
        for entry in fs::read_dir(&dir).map_err(failed)? {
            let entry = entry.map_err(failed)?;
            let name = entry.file_name();
            let name = name
                .to_str()
                .ok_or_else(|| format!("{}: its name is no UTF-8", entry.path().display()))?;
            if skip(name) {
                continue;
            }
            let path = format!("{prefix}{name}");
            if entry.file_type().map_err(failed)?.is_dir() {
                open.push((path + "/", entry.path()));
            } else {
                found.push((path, entry.path()));
            }
        }
    }
    found.sort();
    Ok(found)
}

/// The licence files, named as in [`LICENSES`].
pub fn licenses(root: &Path) -> Result<Vec<File>> {
    LICENSES
        .iter()
        .map(|(source, name)| Ok(File::new(*name, read(&root.join(source))?)))
        .collect()
}

/// The root of the repository around the working directory: the nearest
/// directory that holds Cargo.lock and packaging.
pub fn repo_root() -> Result<PathBuf> {
    let dir = std::env::current_dir().map_err(|e| format!("find the working directory: {e}"))?;
    dir.ancestors()
        .find(|d| d.join("Cargo.lock").exists() && d.join("packaging").exists())
        .map(Path::to_path_buf)
        .ok_or_else(|| "not inside the documentdriver repository (no Cargo.lock beside packaging/ in any parent directory)".to_string())
}

/// Checks that the packages carry the notices of what a Rust build at `root`
/// contains: one of every outside crate in Cargo.lock, at its version, those
/// of the pinned compiler's standard library, and every file of
/// [`NOTICES`]/rust.
pub fn check_notices(root: &Path) -> Result<()> {
    let names: Vec<String> = walk(&root.join(NOTICES).join("rust"), |_| false)?
        .into_iter()
        .map(|(name, _)| format!("rust/{name}"))
        .collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    missing_notices(
        &read_text(&root.join("Cargo.lock"))?,
        &read_text(&root.join("rust-toolchain.toml"))?,
        &names,
        &LICENSES.map(|(_, name)| name),
    )
}

/// The value of the line `key = "value"` when `line` is one.
fn value<'a>(line: &'a str, key: &str) -> Option<&'a str> {
    line.strip_prefix(key)?
        .strip_prefix(" = \"")?
        .strip_suffix('"')
}

/// An error naming each notice that Cargo.lock and rust-toolchain.toml,
/// given as text, ask for and `names` lacks, and each of `names` that no
/// package carries.
pub fn missing_notices(lock: &str, toolchain: &str, names: &[&str], packed: &[&str]) -> Result<()> {
    let mut errs = Vec::new();
    // Only a package from outside the repository has a source.
    let outside = lock.lines().filter(|l| l.starts_with("source = ")).count();
    let mut understood = 0;
    let lines: Vec<&str> = lock.lines().collect();
    for w in lines.windows(4) {
        if w[0] != "[[package]]" || !w[3].starts_with("source = ") {
            continue;
        }
        if let (Some(name), Some(version)) = (value(w[1], "name"), value(w[2], "version")) {
            understood += 1;
            if !names.contains(&format!("rust/crates/{name}-{version}.txt").as_str()) {
                errs.push(format!(
                    "{NOTICES} has no notice of the crate {name} {version}; run tools/licenses.sh"
                ));
            }
        }
    }
    if outside != understood {
        errs.push(format!(
            "not all of the {outside} outside crates of Cargo.lock are understood"
        ));
    }
    match toolchain.lines().find_map(|l| value(l, "channel")) {
        None => errs.push("rust-toolchain.toml pins no compiler".to_string()),
        Some(v) if !names.contains(&format!("rust/{v}/COPYRIGHT-library.html").as_str()) => {
            errs.push(format!(
                "{NOTICES} has no notices of Rust {v}'s standard library; run tools/licenses.sh"
            ));
        }
        Some(_) => {}
    }
    for n in names {
        if !packed.contains(n) {
            errs.push(format!("LICENSES (crates/release) lacks the notice {n}"));
        }
    }
    if errs.is_empty() {
        Ok(())
    } else {
        Err(errs.join("\n"))
    }
}
