//! Command release builds a documentdriver release into a directory
//! (default dist/): the program for linux/amd64 and linux/arm64 (each for
//! glibc and, static, for musl) and darwin/arm64 as
//! documentdriver-VERSION-PLATFORM, those of one format each beside it (docx-VERSION-PLATFORM), one Python wheel per platform carrying it
//! (packaging/python), the npm packages of the JavaScript SDK (packaging/js:
//! one per platform, one with the WebAssembly build, and the SDK), and
//! SHA256SUMS over all of them. The packages have sorted entries and fixed
//! times, so two runs on one commit give identical files. After writing, it
//! checks what it wrote: SHA256SUMS, each wheel's RECORD, and --version of
//! every program that runs here.
//!
//! It publishes nothing. RELEASING.md has the procedure.
//!
//!     cargo run --release -p release -- -version 0.1.0 [-out dist]    build and check
//!         -check          only check the release in -out
//!         -host-wheel     only print the path of this machine's wheel in -out
//!         -programs dir   package the programs in dir
//!
//! It builds the program with tools/rust-release.sh, which needs a Mac for
//! the macOS one. With -programs it compiles nothing and packages the
//! programs in dir, which that script wrote, on more than one machine if need
//! be.
#![forbid(unsafe_code)]

mod files;
mod npm;
mod run;
mod tar;
mod target;
#[cfg(test)]
mod tests;
mod wheel;

use files::{FORMATS, TOOL};
use gostd::{hash, hex};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use target::{TARGETS, WASM};

/// What a step gives, or why it cannot.
type Result<T> = std::result::Result<T, String>;

/// The checksum file of a release, in sha256sum format.
const SUMS: &str = "SHA256SUMS";

/// How the tool is called.
const USAGE: &str =
    "usage: release -version VERSION [-out dir] [-check | -host-wheel | -programs dir]";

/// What the command line asks for.
#[derive(Default)]
struct Options {
    version: String,
    out: Option<PathBuf>,
    check: bool,
    host_wheel: bool,
    programs: Option<PathBuf>,
}

/// The options of a command line; a flag has one dash or two, and its value
/// follows it or '='.
fn options(args: impl IntoIterator<Item = String>) -> Result<Options> {
    let mut o = Options::default();
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let flag = arg
            .strip_prefix("--")
            .or_else(|| arg.strip_prefix('-'))
            .unwrap_or("");
        let (name, given) = flag
            .split_once('=')
            .map_or((flag, None), |(n, v)| (n, Some(v.to_string())));
        match (name, &given) {
            ("check", None) => o.check = true,
            ("host-wheel", None) => o.host_wheel = true,
            ("version" | "out" | "programs", _) => {
                let value = given.or_else(|| args.next()).filter(|v| !v.is_empty());
                let value = value.ok_or_else(|| format!("{arg} needs a value\n{USAGE}"))?;
                match name {
                    "version" => o.version = value,
                    "out" => o.out = Some(value.into()),
                    _ => o.programs = Some(value.into()),
                }
            }
            _ => return Err(format!("unknown argument {arg:?}\n{USAGE}")),
        }
    }
    if o.version.is_empty() {
        return Err(format!("-version is required\n{USAGE}"));
    }
    Ok(o)
}

/// Builds or checks the release the command line names.
fn main() {
    if let Err(e) = options(std::env::args().skip(1)).and_then(|o| release(&o)) {
        eprintln!("release: {e}");
        std::process::exit(1);
    }
}

/// Does what `o` asks for.
fn release(o: &Options) -> Result<()> {
    let py_version = wheel::pep440(&o.version)?;
    let root = files::repo_root()?;
    let out = o.out.clone().unwrap_or_else(|| root.join("dist"));
    if o.host_wheel {
        println!("{}", host_wheel(&out, &py_version)?.display());
        return Ok(());
    }
    files::check_notices(&root)?;
    if !o.check {
        if let Some(programs) = &o.programs {
            build(&root, &o.version, &py_version, &out, programs)?;
        } else {
            let dir =
                gostd::os::mkdir_temp("documentdriver-release-").map_err(|e| e.to_string())?;
            let programs = Path::new(dir.path());
            target::build_programs(&root, &o.version, programs)?;
            build(&root, &o.version, &py_version, &out, programs)?;
        }
    }
    check(&out, &o.version, &py_version)
}

/// The path of the wheel for this machine's platform in `out`.
fn host_wheel(out: &Path, py_version: &str) -> Result<PathBuf> {
    let (os, arch) = target::host();
    TARGETS
        .iter()
        .find(|t| t.is_host())
        .map(|t| out.join(wheel::file_name(py_version, t.tags)))
        .ok_or_else(|| format!("{os}/{arch} is not a release platform"))
}

/// Writes the programs, of the directory `programs`, the wheels, the npm
/// packages and SHA256SUMS into `out`.
fn build(root: &Path, version: &str, py_version: &str, out: &Path, programs: &Path) -> Result<()> {
    let package = wheel::package(root)?;
    let licenses = files::licenses(root)?;
    let private = target::private_dirs(root)?;
    std::fs::create_dir_all(out).map_err(|e| format!("create {}: {e}", out.display()))?;
    // The digest of each file, by its name.
    let mut sums = BTreeMap::new();
    let mut put = |name: String, data: &[u8], exec| {
        files::write(&out.join(&name), data, exec)?;
        sums.insert(name, hex::encode_to_string(&hash::sha256(data)));
        Result::Ok(())
    };
    let mut bins = Vec::new();
    for t in &TARGETS {
        let program = target::read_program(programs, TOOL, version, t, &private)?;
        put(t.binary_name(TOOL, version), &program, true)?;
        for f in FORMATS {
            let program = target::read_program(programs, f, version, t, &private)?;
            put(t.binary_name(f, version), &program, true)?;
        }
        let name = wheel::file_name(py_version, t.tags);
        eprintln!("wheel {name}");
        let whl = wheel::make(py_version, t.tags, &package, &licenses, &program)
            .map_err(|e| format!("{name}: {e}"))?;
        put(name, &whl, false)?;
        bins.push(program);
    }
    let wasm = target::read_program(programs, TOOL, version, &WASM, &private)?;
    for (name, tgz) in npm::make(root, version, &bins, &wasm, &licenses)? {
        eprintln!("npm {name}");
        put(name, &tgz, false)?;
    }
    let sums: String = sums
        .iter()
        .map(|(name, sum)| format!("{sum}  {name}\n"))
        .collect();
    files::write(&out.join(SUMS), sums.as_bytes(), false)
}

/// Checks a release directory: every file SHA256SUMS lists has its digest,
/// it lists every file of the release, each package verifies, and the
/// programs for this machine's platform (raw and in the wheel) report the
/// version.
fn check(out: &Path, version: &str, py_version: &str) -> Result<()> {
    let sums = files::read(&out.join(SUMS))?;
    let sums = String::from_utf8(sums).map_err(|e| format!("{SUMS}: {e}"))?;
    let mut listed = BTreeMap::new();
    for line in sums.lines() {
        let (sum, name) = line
            .split_once("  ")
            .filter(|(_, name)| files::is_clean(name) && !name.contains('/'))
            .ok_or_else(|| format!("{SUMS} line {line:?}: want <sha256>  <name>"))?;
        let data = files::read(&out.join(name)).map_err(|e| format!("{SUMS} lists {name}: {e}"))?;
        if hex::encode_to_string(&hash::sha256(&data)) != sum {
            return Err(format!("{name}: digest differs from {SUMS}"));
        }
        listed.insert(name, data);
    }
    let files = listed.len();
    let mut take = |name: &str| {
        listed
            .remove(name)
            .ok_or_else(|| format!("{SUMS} does not list {name}"))
    };
    for t in &TARGETS {
        let raw = t.binary_name(TOOL, version);
        take(&raw)?;
        let name = wheel::file_name(py_version, t.tags);
        let failed = |e| format!("{name}: {e}");
        let program = wheel::verify(take(&name)?, py_version, t.tags).map_err(failed)?;
        if t.is_host() {
            run::program(&out.join(&raw), version)?;
            run::packed(&program, version).map_err(failed)?;
        }
        eprintln!("ok {name}");
        for f in FORMATS {
            let name = t.binary_name(f, version);
            take(&name)?;
            if t.is_host() {
                run::single(&out.join(&name), f, version)?;
            }
            eprintln!("ok {name}");
        }
    }
    for package in npm::packages() {
        let name = npm::file_name(&package, version);
        npm::verify(&take(&name)?, &package, version).map_err(|e| format!("{name}: {e}"))?;
        eprintln!("ok {name}");
    }
    eprintln!(
        "release {version} in {}: {files} files, {SUMS} ok",
        out.display()
    );
    Ok(())
}
