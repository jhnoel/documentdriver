//! Tests of the packages with stand-ins for the programs; `make release`
//! runs the programs it packs.
use crate::files::{self, COMMANDS, FORMATS, File, LICENSES, TOOL};
use crate::target::{self, TARGETS, Target, WASM};
use crate::{npm, options, run, tar, wheel};
use gostd::json;
use gostd::zip::{DEFLATE, FileHeader, Reader, Writer};
use std::collections::BTreeMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::rc::Rc;

/// The repository.
fn root() -> PathBuf {
    files::repo_root().unwrap()
}

/// Asserts that `got` is an error that has `want` in it.
#[track_caller]
fn refused<T>(what: &str, got: crate::Result<T>, want: &str) {
    match got {
        Ok(_) => panic!("{what}: passed, want an error with {want:?}"),
        Err(e) => assert!(e.contains(want), "{what}: got {e:?}, want {want:?}"),
    }
}

/// A 64-bit ELF program for `machine`, a header alone.
fn elf(machine: u16) -> Vec<u8> {
    let mut b = vec![0; 64];
    b[..7].copy_from_slice(b"\x7fELF\x02\x01\x01");
    b[18..20].copy_from_slice(&machine.to_le_bytes());
    b
}

/// A 64-bit Mach-O program for `cpu`, a header alone.
fn macho(cpu: u32) -> Vec<u8> {
    let mut b = vec![0; 32];
    b[..4].copy_from_slice(b"\xcf\xfa\xed\xfe");
    b[4..8].copy_from_slice(&cpu.to_le_bytes());
    b
}

#[test]
fn versions() {
    for (version, want) in [
        ("0.1.0", "0.1.0"),
        ("1.20.3", "1.20.3"),
        ("0.1.0-dev", "0.1.0.dev0"),
        ("0.1.0-dev4", "0.1.0.dev4"),
        ("0.1.0-a1", "0.1.0a1"),
        ("0.1.0-b", "0.1.0b0"),
        ("2.0.0-rc2", "2.0.0rc2"),
    ] {
        assert_eq!(wheel::pep440(version).as_deref(), Ok(want));
    }
    for bad in [
        "",
        "1",
        "1.2",
        "v1.2.3",
        "01.2.3",
        "1.2.3-beta",
        "1.2.3-dev-1",
        "1.2.3-",
        "1.2.3-rc01",
        "1.2.3+x",
        "1.2.3 ",
        "1.2.3\"",
    ] {
        refused(bad, wheel::pep440(bad), "want MAJOR.MINOR.PATCH");
    }
}

#[test]
fn command_lines() {
    let parse = |line: &str| options(line.split_whitespace().map(String::from));
    let o = parse("-version 0.1.0 --out=dist -check").unwrap();
    assert_eq!(
        (o.version.as_str(), o.out, o.check, o.host_wheel),
        ("0.1.0", Some("dist".into()), true, false)
    );
    let o = parse("--version 0.1.0 -programs dir -host-wheel").unwrap();
    assert_eq!(
        (o.programs, o.check, o.host_wheel),
        (Some("dir".into()), false, true)
    );
    refused("no version", parse("-check"), "-version is required");
    refused("no value", parse("-version"), "needs a value");
    refused("another flag", parse("-version 0.1.0 -publish"), "-publish");
    refused("a bare word", parse("0.1.0"), "unknown argument");
}

#[test]
fn notices() {
    files::check_notices(&root()).unwrap();
    let lock = "version = 4\n\n[[package]]\nname = \"a\"\nversion = \"1.0.0\"\nsource = \"registry\"\n\n[[package]]\nname = \"ours\"\nversion = \"0.0.0\"\n";
    let toolchain = "[toolchain]\nchannel = \"1.2.3\"\n";
    let whole = [
        "rust/crates/a-1.0.0.txt",
        "rust/1.2.3/COPYRIGHT-library.html",
    ];
    files::missing_notices(lock, toolchain, &whole, &whole).unwrap();
    let another =
        format!("{lock}\n[[package]]\nname = \"b\"\nversion = \"2.0.0\"\nsource = \"git\"\n");
    for (what, lock, toolchain, packed, want) in [
        (
            "another version",
            &*lock.replacen("1.0.0", "1.0.1", 1),
            toolchain,
            &whole[..],
            "the crate a 1.0.1",
        ),
        (
            "another crate",
            &another,
            toolchain,
            &whole,
            "the crate b 2.0.0",
        ),
        (
            "another form",
            &lock.replacen("\nsource", "\nother = 1\nsource", 1),
            toolchain,
            &whole,
            "not all of the 1 outside crates",
        ),
        (
            "another compiler",
            lock,
            &toolchain.replace("1.2.3", "1.2.4"),
            &whole,
            "Rust 1.2.4",
        ),
        ("no compiler", lock, "", &whole, "pins no compiler"),
        (
            "not packed",
            lock,
            toolchain,
            &whole[..1],
            "lacks the notice rust/1.2.3/",
        ),
    ] {
        refused(
            what,
            files::missing_notices(lock, toolchain, &whole, packed),
            want,
        );
    }
}

/// A program is taken as it is under its platform's name; one that is not
/// there, is cut short, or is for another platform is an error.
#[test]
fn programs() {
    let programs = [
        ("linux/amd64", elf(62)),
        ("linux/arm64", elf(183)),
        ("darwin/arm64", macho(0x0100_000c)),
        ("wasip1/wasm", b"\0asm\x01\0\0\0".to_vec()),
        // None of these is a platform of a release.
        ("ELF machine 243", elf(243)),
        ("darwin/amd64", macho(0x0100_0007)),
        ("no ELF, Mach-O or", b"#!/bin/sh\n".to_vec()),
        ("ELF header", b"\x7fELF".to_vec()),
        ("Mach-O header", b"\xcf\xfa\xed\xfe".to_vec()),
    ];
    for want in TARGETS.iter().chain([&WASM]) {
        let name = format!("{}/{}", want.os, want.arch);
        assert!(
            programs.iter().any(|(is, _)| *is == name),
            "{name}: the test has no program"
        );
        let dir = gostd::os::mkdir_temp("release-test-").unwrap();
        let dir = Path::new(dir.path());
        refused(
            &name,
            target::read_program(dir, TOOL, "1.2.3", want, &[]),
            "the program documentdriver for ",
        );
        for (is, program) in &programs {
            std::fs::write(dir.join(want.program_name(TOOL, "1.2.3")), program).unwrap();
            let got = target::read_program(dir, TOOL, "1.2.3", want, &[]);
            if *is == name {
                assert_eq!(got.as_ref(), Ok(program), "{name}");
            } else {
                refused(
                    is,
                    got.clone(),
                    &format!("the program documentdriver for {}: ", want.platform()),
                );
                refused(is, got, is);
            }
        }
    }
}

/// A program that ends before what its header names is refused.
#[test]
fn programs_cut_short() {
    let read = |t: &Target, program: &[u8]| {
        let dir = gostd::os::mkdir_temp("release-test-").unwrap();
        let dir = Path::new(dir.path());
        std::fs::write(dir.join(t.program_name(TOOL, "1.2.3")), program).unwrap();
        target::read_program(dir, TOOL, "1.2.3", t, &[])
    };
    let mut linux = elf(62);
    linux[40] = 100; // the section headers: where, how large, how many
    linux[58] = 64;
    linux[60] = 2;
    linux.resize(228, 0);
    read(&TARGETS[0], &linux).unwrap();
    refused("ELF", read(&TARGETS[0], &linux[..227]), "no whole");
    let mut mac = macho(0x0100_000c);
    mac[16] = 1; // one load command, a segment of 8 bytes at 104
    mac.resize(104, 0);
    mac[32] = 0x19;
    mac[36] = 72;
    mac[72] = 104;
    mac[80] = 8;
    mac.resize(112, 0);
    read(&TARGETS[4], &mac).unwrap();
    refused("a segment", read(&TARGETS[4], &mac[..111]), "no whole");
    refused("a command", read(&TARGETS[4], &mac[..90]), "no whole");
}

/// A program that names a file of its builder is refused, and only a path
/// below a directory counts.
#[test]
fn programs_name_no_private_path() {
    let dir = gostd::os::mkdir_temp("release-test-").unwrap();
    let dir = Path::new(dir.path());
    let mut program = elf(62);
    program.extend(b"panicked at /builder/a b/.cargo/registry/lib.rs, /cargo/lib.rs, /roots.rs");
    std::fs::write(dir.join(TARGETS[0].program_name(TOOL, "1.2.3")), program).unwrap();
    for (private, ok) in [
        ("/builder/a b", false),
        ("/builder/a b/", false),
        ("/builder/a b/.cargo", false),
        ("/builder/a", true),
        ("/root", true),
        ("/", true),
        ("", true),
    ] {
        let got = target::read_program(dir, TOOL, "1.2.3", &TARGETS[0], &[private.into()]);
        assert_eq!(got.is_ok(), ok, "{private}: {:?}", got.err());
    }
    assert_eq!(
        target::private_dirs(Path::new("/src/checkout"))
            .unwrap()
            .last()
            .unwrap(),
        Path::new("/src/checkout")
    );
}

/// The names written in this tool are those of the files crates/sdkgen
/// generates from the program's tables: the formats and commands of
/// _spec.py, and the generated files a wheel must hold.
#[test]
fn names_match_the_program() {
    let source = root().join(wheel::SOURCE);
    let spec = std::fs::read_to_string(source.join("_spec.py")).unwrap();
    let (_, tables) = spec.split_once("\nCOMMANDS: ").unwrap();
    let (tables, _) = tables.split_once("\n}\n").unwrap();
    let keys = |indent: &str| {
        let mut keys: Vec<&str> = tables
            .lines()
            .filter_map(|l| {
                l.strip_prefix(indent)?
                    .strip_prefix('"')?
                    .strip_suffix("\": {")
            })
            .collect();
        keys.sort_unstable();
        keys.dedup();
        keys
    };
    assert_eq!(keys("    "), FORMATS);
    let mut commands = keys("        ");
    commands.push("help");
    commands.sort_unstable();
    commands.dedup();
    assert_eq!(commands, COMMANDS);

    let mut generated = vec![wheel::TYPED.to_string()];
    for f in wheel::package(&root()).unwrap() {
        if f.name.ends_with(".py") && f.data.starts_with(b"# Generated by crates/sdkgen ") {
            generated.push(f.name);
        }
    }
    generated.sort();
    assert_eq!(generated, wheel::required_files());
}

/// The import package and the licences.
fn package() -> (Vec<File>, Vec<File>) {
    let (package, licenses) = (
        wheel::package(&root()).unwrap(),
        files::licenses(&root()).unwrap(),
    );
    assert_eq!(package[0].name, "documentdriver/__init__.py");
    for (license, text) in
        licenses
            .iter()
            .zip(["Apache License", "SIL Open Font License", "Bitstream Vera"])
    {
        assert!(
            String::from_utf8_lossy(&license.data).contains(text),
            "{}",
            license.name
        );
    }
    (package, licenses)
}

/// The entries of a wheel.
fn unzip(wheel: &[u8]) -> Vec<File> {
    let zr = Reader::new(Rc::new(wheel.to_vec())).unwrap();
    zr.file
        .iter()
        .map(|f| File {
            name: f.name_str().into_owned(),
            data: f.read_all().unwrap(),
            exec: (f.external_attrs >> 16) & 0o111 != 0,
        })
        .collect()
}

/// A wheel is the same bytes each time and passes; one for other tags, with
/// a changed program, out of order or written by streaming does not.
#[test]
fn wheels() {
    let (package, licenses) = package();
    let make =
        |tags: &[&str]| wheel::make("1.2.3rc1", tags, &package, &licenses, b"the program").unwrap();
    let both = ["manylinux2014_x86_64", "musllinux_1_1_x86_64"];
    assert_eq!(
        wheel::file_name("1.2.3rc1", &both),
        "documentdriver-1.2.3rc1-py3-none-manylinux2014_x86_64.musllinux_1_1_x86_64.whl"
    );
    let whl = make(&both);
    assert!(whl == make(&both), "two builds of one wheel differ");
    let verify = |whl: &[u8], tags: &[&str]| wheel::verify(whl.to_vec(), "1.2.3rc1", tags);
    assert_eq!(verify(&whl, &both).unwrap(), b"the program");
    refused(
        "other tags",
        verify(&whl, &["macosx_11_0_arm64"]),
        "WHEEL is",
    );
    refused("a tag more", verify(&whl, &both[..1]), "WHEEL is");
    refused("a tag less", verify(&make(&both[..1]), &both), "WHEEL is");
    refused(
        "another version",
        wheel::verify(whl.clone(), "1.2.4", &both),
        "no documentdriver-1.2.4",
    );

    let entries = unzip(&whl);
    assert!(
        wheel::zip(&entries).unwrap() == whl,
        "the same entries give another wheel"
    );
    let changed = |change: &dyn Fn(&mut Vec<File>)| {
        let mut entries = entries.clone();
        change(&mut entries);
        verify(&wheel::zip(&entries).unwrap(), &both)
    };
    let program = entries.iter().position(|f| f.exec).unwrap();
    refused(
        "a changed program",
        changed(&|e| e[program].data = b"tampered".to_vec()),
        "scripts/documentdriver: RECORD hash",
    );
    refused(
        "no program bit",
        changed(&|e| e[program].exec = false),
        "not executable",
    );
    refused(
        "a file more",
        changed(&|e| e.insert(0, File::new("more", "x"))),
        "more is not in RECORD",
    );
    refused(
        "a file less",
        changed(&|e| drop(e.remove(0))),
        "which the wheel lacks",
    );
    refused(
        "a file twice",
        changed(&|e| e.insert(0, e[0].clone())),
        "appears twice",
    );
    refused(
        "RECORD first",
        changed(&|e| e.rotate_right(1)),
        "not the last entry",
    );
    refused(
        "a path up",
        wheel::zip(&[File::new("../x", "")]),
        "clean relative path",
    );

    // The same entries written by streaming carry data descriptors.
    let mut zw = Writer::new(Vec::new());
    for f in &entries {
        let header = FileHeader {
            name: f.name.clone().into_bytes(),
            method: DEFLATE,
            ..FileHeader::default()
        };
        zw.create_header(header).unwrap();
        zw.write_all(&f.data).unwrap();
    }
    zw.close().unwrap();
    refused(
        "a streamed wheel",
        verify(&zw.into_inner(), &both),
        "data descriptor",
    );
}

#[test]
fn generated_wheel_files() {
    assert_eq!(
        wheel::wheel_file(&["a", "b"]),
        "Wheel-Version: 1.0\nGenerator: documentdriver crates/release\nRoot-Is-Purelib: false\nTag: py3-none-a\nTag: py3-none-b\n"
    );
    assert_eq!(
        wheel::digests_module("1.2.3", b"x"),
        r#"# Generated by crates/release when the wheel was built; do not edit.
VERSION = "1.2.3"
DIGESTS = {
    "documentdriver": "2d711642b726b04401627ca9fbac32f5c8530fb1903cc4db02258717921a4881",
}
TOOLS = ["docx", "pptx", "vsdx", "xlsx"]
COMMANDS = ["apply", "create", "diff", "find", "help", "media", "read", "render", "validate", "xml"]
"#
    );
    let meta = wheel::metadata("1.2.3");
    for want in [
        "\nLicense-Expression: Apache-2.0 AND OFL-1.1 AND Bitstream-Vera AND LicenseRef-Arev AND MIT AND Zlib AND Unicode-3.0 AND BSD-2-Clause AND BSD-3-Clause AND Apache-2.0 WITH LLVM-exception\n",
        "\nLicense-File: LICENSE\n",
        "\nLicense-File: fonts/OFL.txt\n",
        "\nClassifier: Typing :: Typed\n",
        " docx, pptx, vsdx and xlsx documents ",
    ] {
        assert!(meta.contains(want), "METADATA lacks {want:?}");
    }
    let (sdk, low) = (
        meta.find("docx.open(").unwrap(),
        meta.find("documentdriver.run(").unwrap(),
    );
    assert!(sdk < low, "the description shows run() before the SDK");
}

/// A wheel that lacks a licence, py.typed or a generated module, or holds a
/// file that is not Python, is refused.
#[test]
fn wheel_contents() {
    let (package, licenses) = package();
    let tags = ["macosx_11_0_arm64"];
    let verify = |package: &[File], licenses: &[File]| {
        wheel::verify(
            wheel::make("1.2.3", &tags, package, licenses, b"x").unwrap(),
            "1.2.3",
            &tags,
        )
    };
    let without = |files: &[File], name: &str| -> Vec<File> {
        files.iter().filter(|f| f.name != name).cloned().collect()
    };
    let with = |name: &str| [&package[..], &[File::new(name, "")]].concat();
    for (_, name) in LICENSES {
        refused(name, verify(&package, &without(&licenses, name)), name);
    }
    for name in wheel::required_files() {
        refused(&name, verify(&without(&package, &name), &licenses), &name);
    }
    verify(&with("documentdriver/docx/_stub.pyi"), &licenses).unwrap();
    for name in [
        "documentdriver/notes.txt",
        "documentdriver/docx/py.typed",
        "documentdriver/x.pyc",
    ] {
        refused(name, verify(&with(name), &licenses), name);
    }
}

/// A packed program runs from the wheel, and one that answers with another
/// version or format is refused.
#[cfg(unix)]
#[test]
fn packed_programs_run() {
    let stub = |version: &str, usage: &str| {
        format!(
            r#"#!/bin/sh
case "$1" in
--version) echo '{{"tool":"documentdriver","version":"{version}","formats":["docx","pptx","vsdx","xlsx"]}}' ;;
*) echo "usage: {usage} $1 <command> [arguments]" ;;
esac
"#
        )
    };
    let (package, licenses) = package();
    let tags = TARGETS[0].tags;
    let whl = wheel::make(
        "0.0.1.dev7",
        tags,
        &package,
        &licenses,
        stub("0.0.1-dev7", TOOL).as_bytes(),
    )
    .unwrap();
    run::packed(
        &wheel::verify(whl, "0.0.1.dev7", tags).unwrap(),
        "0.0.1-dev7",
    )
    .unwrap();
    refused(
        "a version",
        run::packed(stub("0.0.1", TOOL).as_bytes(), "0.0.1-dev7"),
        "want tool",
    );
    refused(
        "a help",
        run::packed(stub("0.0.1", "other").as_bytes(), "0.0.1"),
        "docx help printed",
    );
    refused(
        "a failure",
        run::packed(b"#!/bin/sh\nexit 3\n", "0.0.1"),
        "--version: ",
    );
}

/// The npm packages of a release with stand-ins for the programs.
fn npm_packages() -> BTreeMap<String, Vec<u8>> {
    let programs: Vec<Vec<u8>> = TARGETS
        .iter()
        .map(|t| t.npm_platform().into_bytes())
        .collect();
    let licenses = files::licenses(&root()).unwrap();
    npm::make(&root(), "1.2.3-rc1", &programs, b"\0asm", &licenses).unwrap()
}

/// The npm packages pass, are the same bytes each time, and one that is
/// damaged or of another version is refused.
#[test]
fn npm() {
    let (made, again) = (npm_packages(), npm_packages());
    let names = npm::packages();
    assert_eq!(
        (made.len(), names.last().unwrap().as_str()),
        (names.len(), TOOL)
    );
    for name in &names {
        let file = &made[&npm::file_name(name, "1.2.3-rc1")];
        assert!(
            *file == again[&npm::file_name(name, "1.2.3-rc1")],
            "{name}: two builds differ"
        );
        npm::verify(file, name, "1.2.3-rc1").unwrap();
        refused(
            name,
            npm::verify(file, name, "1.2.4"),
            "package.json has no",
        );
        refused(
            name,
            npm::verify(&file[..file.len() - 1], name, "1.2.3-rc1"),
            "",
        );
    }
    for (t, want) in TARGETS
        .iter()
        .zip([r#""libc": ["glibc"]"#, "", r#""libc": ["musl"]"#, "", ""])
    {
        let m = npm::manifest("1.2.3", t);
        assert!(json::valid(m.as_bytes()) && m.contains(want), "{m}");
        assert_eq!(m.contains("libc"), t.os == "linux", "{m}");
    }
}

/// A package without its program or without any one licence is refused.
#[test]
fn npm_contents() {
    let name = &npm::packages()[0];
    let manifest = File::new("package.json", npm::manifest("1.2.3", &TARGETS[0]));
    let bare = tar::pack(std::slice::from_ref(&manifest)).unwrap();
    refused(
        "no program",
        npm::verify(&bare, name, "1.2.3"),
        "executable",
    );
    let mut whole = vec![
        manifest,
        File::new("README.md", "x"),
        File::program("bin/documentdriver", "x"),
    ];
    whole.extend(LICENSES.map(|(_, l)| File::new(format!("licenses/{l}"), "x")));
    npm::verify(&tar::pack(&whole).unwrap(), name, "1.2.3").unwrap();
    for (_, l) in LICENSES {
        let short: Vec<File> = whole
            .iter()
            .filter(|f| !f.name.ends_with(&format!("licenses/{l}")))
            .cloned()
            .collect();
        refused(
            l,
            npm::verify(&tar::pack(&short).unwrap(), name, "1.2.3"),
            l,
        );
    }
    refused(
        "a path up",
        npm::verify(&tar::pack(&[File::new("../x", "")]).unwrap(), name, "1.2.3"),
        "no file under package/",
    );
    refused(
        "a long name",
        tar::pack(&[File::new("x".repeat(100), "")]),
        "over 100 bytes",
    );
}

/// A WebAssembly package without its program, without a font it names, or
/// with one it does not name is refused.
#[test]
fn wasm_contents() {
    let (module, font) = ("\0asm", "\0\x01\0\0");
    let names = r#"export default { "A.ttf": new URL("./fonts/A.ttf", import.meta.url) };"#;
    let verify = |files: &[(&str, &str)]| {
        npm::verify_wasm(
            &files
                .iter()
                .map(|(n, d)| (n.to_string(), d.as_bytes().to_vec()))
                .collect(),
        )
    };
    let whole = [
        ("documentdriver.wasm", module),
        ("fonts.js", names),
        ("fonts/A.ttf", font),
    ];
    verify(&whole).unwrap();
    refused("no program", verify(&whole[1..]), "no WebAssembly module");
    refused("no font", verify(&whole[..2]), "fonts/A.ttf");
    refused(
        "a page for a font",
        verify(&[whole[0], whole[1], ("fonts/A.ttf", "<html>")]),
        "fonts/A.ttf",
    );
    refused(
        "a font not named",
        verify(&[whole[0], whole[1], whole[2], ("fonts/B.ttf", font)]),
        "fonts/B.ttf",
    );
    refused("no names", verify(&whole[..1]), "names no font");
}

/// The SDK's manifest names every package that carries the program, so a
/// new target cannot be left out.
#[test]
fn npm_dependencies() {
    let files = npm::read_source(&root().join(npm::SOURCE), "1.2.3").unwrap();
    let manifest = files.iter().find(|f| f.name == "package.json").unwrap();
    let manifest = String::from_utf8_lossy(&manifest.data);
    for name in npm::packages().iter().filter(|n| *n != TOOL) {
        assert!(
            manifest.contains(&format!("\"{name}\": \"1.2.3\"")),
            "package.json does not depend on {name}"
        );
    }
}
