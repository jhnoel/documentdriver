//! The platforms of a release and their programs.
use crate::Result;
use crate::files::read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// One platform a release builds for. Linux has two programs for each
/// architecture. The one without a `libc` uses the system's glibc, 2.17 or
/// later, which is what manylinux2014 promises. The musl one is static, for
/// the systems without glibc (musllinux).
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Target {
    /// The system and the architecture as the files of a release name them.
    pub os: &'static str,
    pub arch: &'static str,
    /// "musl", or empty for the system's own.
    pub libc: &'static str,
    /// The platform tags of its wheel (PEP 425), in order. The wheel's file
    /// name joins them with '.'.
    pub tags: &'static [&'static str],
}

/// The platforms of a release, in output order.
pub const TARGETS: [Target; 5] = [
    Target {
        os: "linux",
        arch: "amd64",
        libc: "",
        tags: &["manylinux2014_x86_64"],
    },
    Target {
        os: "linux",
        arch: "arm64",
        libc: "",
        tags: &["manylinux2014_aarch64"],
    },
    Target {
        os: "linux",
        arch: "amd64",
        libc: "musl",
        tags: &["musllinux_1_1_x86_64"],
    },
    Target {
        os: "linux",
        arch: "arm64",
        libc: "musl",
        tags: &["musllinux_1_1_aarch64"],
    },
    Target {
        os: "darwin",
        arch: "arm64",
        libc: "",
        tags: &["macosx_11_0_arm64"],
    },
];

/// The WebAssembly build. It has no wheel and no release file of its own.
pub const WASM: Target = Target {
    os: "wasip1",
    arch: "wasm",
    libc: "",
    tags: &[],
};

impl Target {
    /// Its name in the files of a release and in tools/rust-release.sh:
    /// linux-amd64, linux-amd64-musl.
    pub fn platform(&self) -> String {
        joined(self.os, self.arch, self.libc)
    }

    /// Node's name of it, as in linux-x64, with the C library of the static
    /// programs: linux-x64-musl.
    pub fn npm_platform(&self) -> String {
        joined(self.os, self.npm_arch(), self.libc)
    }

    /// Node's name of the architecture.
    pub fn npm_arch(&self) -> &'static str {
        if self.arch == "amd64" {
            "x64"
        } else {
            self.arch
        }
    }

    /// The release file name of its program `tool`, documentdriver or the name of
    /// the format it is for alone: documentdriver-0.1.0-linux-amd64.
    pub fn binary_name(&self, tool: &str, version: &str) -> String {
        format!("{tool}-{version}-{}", self.platform())
    }

    /// The file name tools/rust-release.sh gives its program:
    /// [`Target::binary_name`], and the WebAssembly build with its extension.
    pub fn program_name(&self, tool: &str, version: &str) -> String {
        let extension = if *self == WASM { ".wasm" } else { "" };
        self.binary_name(tool, version) + extension
    }

    /// Reports whether the programs of this target run on this machine.
    pub fn is_host(&self) -> bool {
        (self.os, self.arch) == host()
    }
}

/// `os`-`arch`, and `libc` after it when there is one.
fn joined(os: &str, arch: &str, libc: &str) -> String {
    if libc.is_empty() {
        format!("{os}-{arch}")
    } else {
        format!("{os}-{arch}-{libc}")
    }
}

/// This machine's system and architecture, in the names of [`Target`].
pub fn host() -> (&'static str, &'static str) {
    let os = match std::env::consts::OS {
        "macos" => "darwin",
        os => os,
    };
    let arch = match std::env::consts::ARCH {
        "x86_64" => "amd64",
        "aarch64" => "arm64",
        arch => arch,
    };
    (os, arch)
}

/// Compiles the program for every target and the WebAssembly build into
/// `dir` with tools/rust-release.sh, which makes them a function of the
/// source, the version and the pinned compiler alone. The one for macOS
/// needs Apple's linker, so without a Mac it builds nothing.
pub fn build_programs(root: &Path, version: &str, dir: &Path) -> Result<()> {
    if host().0 != "darwin" {
        return Err("the program for macOS is built on a Mac: run the release there, or name the directory of all programs with -programs".to_string());
    }
    let status = Command::new(root.join("tools/rust-release.sh"))
        .arg(version)
        .arg(dir)
        .args(TARGETS.iter().chain([&WASM]).map(Target::platform))
        // What it prints is no output of this tool.
        .stdout(Stdio::from(std::io::stderr()))
        .status()
        .map_err(|e| format!("build the programs: {e}"))?;
    if status.success() {
        Ok(())
    } else {
        Err(format!("build the programs: {status}"))
    }
}

/// The program `tool` for `t` from the directory `programs`, once its header says it
/// is one. It must not name the directories `private`, those of the machine
/// that built it.
pub fn read_program(
    programs: &Path,
    tool: &str,
    version: &str,
    t: &Target,
    private: &[PathBuf],
) -> Result<Vec<u8>> {
    let name = t.program_name(tool, version);
    let program = read(&programs.join(&name));
    let checked = program.and_then(|b| {
        check_no_paths(&b, private)?;
        let got = platform_of(&b).map_err(|e| format!("{name}: {e}"))?;
        if got == format!("{}/{}", t.os, t.arch) {
            Ok(b)
        } else {
            Err(format!("{name}: it is a program for {got}"))
        }
    });
    checked.map_err(|e| format!("the program {tool} for {}: {e}", t.platform()))
}

/// The directories of this machine no program may name: the home directory,
/// cargo's and the checkout.
pub fn private_dirs(root: &Path) -> Result<Vec<PathBuf>> {
    let dir = |name| {
        std::env::var_os(name)
            .map(PathBuf::from)
            .filter(|d| !d.as_os_str().is_empty())
    };
    let home = dir("HOME").ok_or("find the home directory: HOME is not set")?;
    Ok([Some(home), dir("CARGO_HOME"), Some(root.to_path_buf())]
        .into_iter()
        .flatten()
        .collect())
}

/// Fails when `program` names something below one of `dirs`: a panic message
/// names its source file, which tells who built the program and makes it
/// differ from one machine to the next.
fn check_no_paths(program: &[u8], dirs: &[PathBuf]) -> Result<()> {
    for dir in dirs {
        let mut below = dir.as_os_str().as_encoded_bytes().to_vec();
        while below.last() == Some(&b'/') {
            below.pop();
        }
        if below.is_empty() {
            continue; // unset, or no directory that gives anything away
        }
        below.push(b'/');
        if gostd::strings::bytes::contains(program, &below) {
            return Err(format!("it names a path below {}", dir.display()));
        }
    }
    Ok(())
}

/// The system and architecture a program runs on, as its header says it: a
/// 64-bit ELF file is for linux, a Mach-O file for darwin, and a WebAssembly
/// module for wasip1. A directory given with -programs may hold a file under
/// another platform's name, and only a user of that platform would notice.
/// A file that ends before what its header names is refused too.
fn platform_of(program: &[u8]) -> Result<String> {
    if program.starts_with(b"\0asm") {
        Ok(format!("{}/{}", WASM.os, WASM.arch))
    } else if program.starts_with(b"\x7fELF") {
        elf(program).ok_or_else(|| {
            "read its ELF header: it is no whole 64-bit little-endian file".to_string()
        })
    } else if program.starts_with(b"\xcf\xfa\xed\xfe") {
        macho(program).ok_or_else(|| "read its Mach-O header: it is no whole file".to_string())
    } else {
        Err("it is no ELF, Mach-O or WebAssembly program".to_string())
    }
}

/// The `N` bytes of `b` at `at`.
fn bytes<const N: usize>(b: &[u8], at: usize) -> Option<[u8; N]> {
    b.get(at..at.checked_add(N)?)?.try_into().ok()
}

/// The platform of a 64-bit little-endian ELF file that reaches the end of
/// its section headers, which come last.
fn elf(b: &[u8]) -> Option<String> {
    let header: [u8; 64] = bytes(b, 0)?;
    if header[4..6] != [2, 1] {
        return None;
    }
    let half = |at| bytes(&header, at).map(u16::from_le_bytes);
    let sections = usize::try_from(u64::from_le_bytes(bytes(&header, 40)?)).ok()?;
    let size = usize::from(half(58)?) * usize::from(half(60)?);
    if sections.checked_add(size)? > b.len() {
        return None;
    }
    Some(match half(18)? {
        62 => "linux/amd64".to_string(),
        183 => "linux/arm64".to_string(),
        machine => format!("linux on the ELF machine {machine}"),
    })
}

/// The platform of a 64-bit Mach-O file that holds its load commands and
/// every segment they name.
fn macho(b: &[u8]) -> Option<String> {
    let word = |at| bytes(b, at).map(u32::from_le_bytes);
    let mut at = 32;
    b.get(..at)?;
    for _ in 0..word(16)? {
        let (command, size) = (word(at)?, usize::try_from(word(at + 4)?).ok()?);
        if size < 8 {
            return None;
        }
        b.get(at..at.checked_add(size)?)?;
        if command == 0x19 {
            let long = |at| bytes(b, at).map(u64::from_le_bytes);
            let end = long(at + 40)?.checked_add(long(at + 48)?)?;
            if end > b.len() as u64 {
                return None;
            }
        }
        at += size;
    }
    Some(match word(4)? {
        0x0100_0007 => "darwin/amd64".to_string(),
        0x0100_000c => "darwin/arm64".to_string(),
        cpu => format!("darwin on the Mach-O CPU {cpu:#x}"),
    })
}
