//! Hostile packages through the real program: whatever the document is, a
//! command ends in bounded time and memory with a result or with one errors
//! object, never with a crash.
//!
//! With `DD_GO=<path>` every command also runs in the Go program, and both
//! must give the same exit code and streams.

use gostd::flate;
use gostd::zip::{DEFLATE, FileHeader, Reader, Writer};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::rc::Rc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

/// A format: a document of the recorded cases, the part of it that holds the
/// content, and the start and end of an element that nests in it.
struct Format {
    name: &'static str,
    case: &'static str,
    part: &'static str,
    nest: (&'static str, &'static str),
    commands: &'static [&'static [&'static str]],
}

const PLAN: &str = r#"{MODE"ops": [{"op": "document.set_properties", "title": "Another title"}]}"#;

const FORMATS: [Format; 4] = [
    Format {
        name: "docx",
        case: "docx/read/0954c8cf086a",
        part: "word/document.xml",
        nest: ("<w:sdt><w:sdtContent>", "</w:sdtContent></w:sdt>"),
        commands: &[
            &["read", "in"],
            &["find", "in", "a"],
            &["validate", "in"],
            &["xml", "in"],
            &["apply", "in", "plan.json", "-o", "out"],
        ],
    },
    Format {
        name: "pptx",
        case: "pptx/read/070ab05d046b",
        part: "ppt/slides/slide1.xml",
        nest: ("<p:grpSp><p:nvGrpSpPr/><p:grpSpPr/>", "</p:grpSp>"),
        commands: &[
            &["read", "in"],
            &["read", "in", "--slide", "slide1"],
            &["find", "in", "a"],
            &["xml", "in", "slide1/s2"],
            &["render", "in", "--slide", "slide1", "-o", "out"],
            &["apply", "in", "plan.json", "-o", "out"],
        ],
    },
    Format {
        name: "xlsx",
        case: "xlsx/read/15881c51f000",
        part: "worksheets/sheet1.xml",
        nest: ("<extLst>", "</extLst>"),
        commands: &[
            &["read", "in"],
            &["find", "in", "a"],
            &["apply", "in", "plan.json", "-o", "out"],
        ],
    },
    Format {
        name: "vsdx",
        case: "vsdx/read/059b2037ad3e",
        part: "visio/pages/page1.xml",
        nest: ("<Shapes><Shape ID='9' Type='Group'>", "</Shape></Shapes>"),
        commands: &[
            &["read", "in"],
            &["read", "in", "--page", "page0"],
            &["find", "in", "a"],
            &["xml", "in", "page0/s1"],
            &["media", "in", "page0/s1", "-o", "out"],
            &["render", "in", "--page", "page0", "-o", "out"],
            &["apply", "in", "plan.json", "-o", "out"],
        ],
    },
];

/// The members of a package, in order.
type Members = Vec<(String, Vec<u8>)>;

impl Format {
    /// The members of the format's document.
    fn members(&self) -> Members {
        let store = parity::Store {
            root: Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/cases"),
        };
        let text = std::fs::read_to_string(store.root.join(self.case).join("case")).unwrap();
        let case = parity::Case::parse(self.case, &text).unwrap();
        let zip = Reader::new(Rc::new(store.blob(&case.inputs[0].1).unwrap())).unwrap();
        let out: Members = zip
            .file
            .iter()
            .map(|f| (f.header.name_str().into_owned(), f.read_all().unwrap()))
            .collect();
        assert!(
            out.iter().any(|m| m.0 == self.part),
            "{} has no {}",
            self.case,
            self.part
        );
        out
    }
    /// The document with `change` applied to its content part.
    fn with(&self, change: impl Fn(&str) -> String) -> Vec<u8> {
        self.with_part(self.part, change)
    }
    /// The document with `change` applied to one of its parts.
    fn with_part(&self, part: &str, change: impl Fn(&str) -> String) -> Vec<u8> {
        let mut all = self.members();
        let m = all.iter_mut().find(|m| m.0 == part).unwrap();
        m.1 = change(std::str::from_utf8(&m.1).unwrap()).into_bytes();
        zip(&all)
    }
}

/// The package of `members`.
fn zip(members: &Members) -> Vec<u8> {
    let mut w = Writer::new(Vec::new());
    for (name, body) in members {
        w.create_header(FileHeader {
            name: name.clone().into(),
            method: DEFLATE,
            ..Default::default()
        })
        .unwrap();
        w.write_all(body).unwrap();
    }
    w.close().unwrap();
    w.into_inner()
}

/// DEFLATE data of `times` times `unit`, which is compressed once.
fn repeated(unit: &[u8], times: usize) -> Vec<u8> {
    let mut w = flate::Writer::new(Vec::new(), 9).unwrap();
    w.write_all(unit).unwrap();
    w.sync_flush().unwrap();
    let mut out = w.into_inner().repeat(times);
    out.extend([0x01, 0, 0, 0xff, 0xff]); // an empty last block
    out
}

/// A package whose member `part` is the raw DEFLATE data `body`, with a
/// header that claims a hundred bytes.
fn zip_raw(members: &Members, part: &str, body: &[u8]) -> Vec<u8> {
    let mut w = Writer::new(Vec::new());
    for (name, plain) in members {
        let mut h = FileHeader {
            name: name.clone().into(),
            method: DEFLATE,
            ..Default::default()
        };
        if name != part {
            w.create_header(h).unwrap();
            w.write_all(plain).unwrap();
            continue;
        }
        h.compressed_size64 = body.len() as u64;
        h.uncompressed_size64 = 4 << 30;
        w.create_raw(h).unwrap();
        w.write_all(body).unwrap();
    }
    w.close().unwrap();
    w.into_inner()
}

/// The longest any command may take. A debug build is far slower.
const TIME: Duration = Duration::from_secs(if cfg!(debug_assertions) { 120 } else { 15 });

/// The most memory a program had, in bytes, by the report of macOS's
/// `time -l`: resident, or its footprint, which also counts compressed pages.
fn peak_memory(report: &str) -> u64 {
    ["maximum resident set size", "peak memory footprint"]
        .map(|name| {
            let line = report.lines().find_map(|l| l.trim().strip_suffix(name));
            line.unwrap_or_else(|| panic!("no {name}: {report}"))
                .trim()
                .parse()
                .unwrap()
        })
        .into_iter()
        .max()
        .unwrap()
}

/// A directory for one test's runs, removed at its end.
struct Bench {
    dir: PathBuf,
    /// The address space the program may use, in MiB, 256 of them its stack.
    memory: u64,
}

impl Bench {
    fn new(name: &str, memory: u64) -> Bench {
        let dir = Path::new(env!("CARGO_TARGET_TMPDIR"))
            .join(format!("limits-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Bench { dir, memory }
    }

    /// Runs `bin` with `memory` KiB of address space. macOS cannot limit
    /// that, so there the program's peak memory is measured and held to it.
    fn run(&self, bin: &Path, memory: &str, format: &str, args: &[&str]) -> (i32, String, String) {
        let file = format!("in.{format}");
        let out = format!("out.{format}");
        let args = args.iter().map(|a| match *a {
            "in" => &file,
            "out" => &out,
            a => a,
        });
        let start = Instant::now();
        let peak = self.dir.join("peak");
        let mut command = if cfg!(target_os = "macos") {
            let mut c = Command::new("/usr/bin/time");
            c.args(["-l", "-o"]).arg(&peak);
            c
        } else {
            let mut c = Command::new("/bin/sh");
            c.args(["-c", &format!("ulimit -v {memory}; exec \"$0\" \"$@\"")]);
            c
        };
        let done = command
            .arg(bin)
            .arg(format)
            .args(args)
            .current_dir(&self.dir)
            .env("DD_SOFFICE", "/nonexistent")
            .env("PPTX_SOFFICE", "/nonexistent")
            .output()
            .unwrap();
        assert!(
            memory == "unlimited" || start.elapsed() < TIME,
            "{format}: took {:?}",
            start.elapsed()
        );
        if cfg!(target_os = "macos") && memory != "unlimited" {
            let used = peak_memory(&std::fs::read_to_string(&peak).unwrap()) >> 10;
            assert!(
                used <= memory.parse().unwrap(),
                "{format}: used {used} KiB of {memory}"
            );
        }
        let code = done.status.code().unwrap_or(-1);
        (
            code,
            String::from_utf8(done.stdout).unwrap(),
            String::from_utf8(done.stderr).unwrap(),
        )
    }

    /// Runs every command of the format over `doc` and returns the messages
    /// of those that fail.
    fn all(&self, f: &Format, what: &str, doc: &[u8]) -> Vec<String> {
        std::fs::write(self.dir.join(format!("in.{}", f.name)), doc).unwrap();
        let mode = if f.name == "docx" {
            "\"change_mode\": \"direct\", "
        } else {
            ""
        };
        std::fs::write(self.dir.join("plan.json"), PLAN.replace("MODE", mode)).unwrap();
        let mut messages = Vec::new();
        for args in f.commands {
            let _ = std::fs::remove_file(self.dir.join(format!("out.{}", f.name))); // from the run before
            let got = self.run(
                Path::new(env!("CARGO_BIN_EXE_documentdriver")),
                &(self.memory << 10).to_string(),
                f.name,
                args,
            );
            let (code, stdout, stderr) = &got;
            let context = || {
                format!(
                    "{what}: {} {}: exit {code}: {:.600}",
                    f.name,
                    args.join(" "),
                    stderr
                )
            };
            if let Some(go) = std::env::var_os("DD_GO") {
                // This one only bounds the time and is not compared.
                if what == "most entries" && args[0] == "validate" {
                    continue;
                }
                let out = self.dir.join(format!("out.{}", f.name));
                let wrote = std::fs::read(&out).ok();
                let _ = std::fs::remove_file(&out); // for Go to write
                let want = self.run(Path::new(&go), "unlimited", f.name, args);
                assert!(
                    !args.contains(&"out") || std::fs::read(&out).ok() == wrote,
                    "{}: the files differ",
                    context()
                );
                assert!(
                    got == want,
                    "{}\nGo: exit {}: {:.600}\n{:.300}\n{:.300}",
                    context(),
                    want.0,
                    want.2,
                    stdout,
                    want.1
                );
            }
            assert!(
                !stdout.contains("root:x:") && !stderr.contains("root:x:"),
                "{}",
                context()
            );
            match code {
                0 => assert!(stderr.is_empty(), "{}", context()),
                1 => {
                    let v = gostd::json::parse(stderr.as_bytes())
                        .unwrap_or_else(|e| panic!("{e}: {}", context()));
                    assert!(
                        matches!(v, gostd::json::Value::Object(_))
                            && stderr.contains("\"errors\":[{\"code\":"),
                        "{}",
                        context()
                    );
                    messages.push(stderr.clone());
                }
                _ => panic!("{}", context()),
            }
        }
        messages
    }

    /// Runs every command over `doc` and requires that at least one fails
    /// and that every failure says `want`.
    #[track_caller]
    fn refused(&self, f: &Format, what: &str, doc: &[u8], want: &str) {
        let messages = self.all(f, what, doc);
        if std::env::var_os("LIMITS_SHOW").is_some() {
            println!(
                "{what} {}: {} of {}: {:.300}",
                f.name,
                messages.len(),
                f.commands.len(),
                messages.first().map_or("", |m| m)
            );
        }
        assert!(
            !messages.is_empty(),
            "{what}: every {} command succeeds",
            f.name
        );
        for m in messages {
            assert!(
                m.contains(want),
                "{what}: {}: {m:.600}, want {want:?}",
                f.name
            );
        }
    }
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir); // only scratch files
    }
}

#[test]
fn compression_ratio() {
    let b = Bench::new("ratio", 1024);
    let spaces = vec![b' '; 1 << 20];
    for f in &FORMATS {
        b.refused(
            f,
            "ratio",
            &zip_raw(&f.members(), f.part, &repeated(&spaces, 200)),
            "1000:1",
        );
    }
}

#[test]
fn part_size() {
    let b = Bench::new("part", 1536);
    // Blocks that compress about 200:1, so that only the size stops them.
    let mut unit = "<!-- comment -->".repeat(1 << 12).into_bytes();
    for (i, c) in unit.iter_mut().enumerate().filter(|(i, _)| i % 1024 == 6) {
        *c = b'a' + (i / 1024 * 7 % 26) as u8;
    }
    for f in &FORMATS {
        b.refused(
            f,
            "part size",
            &zip_raw(&f.members(), f.part, &repeated(&unit, 1 << 13)),
            "268435456 bytes",
        );
    }
}

#[test]
fn entries() {
    let b = Bench::new("entries", 1024);
    for f in &FORMATS {
        let mut all = f.members();
        let n = 20_001 - all.len();
        all.extend((0..n).map(|i| (format!("x/{i}.xml"), Vec::new())));
        b.refused(f, "entries", &zip(&all), "20001 zip entries");
        all.pop();
        b.all(f, "most entries", &zip(&all));
    }
}

/// Every directory entry names the data of the content part.
#[test]
fn shared_data() {
    let b = Bench::new("shared", 1024);
    for f in &FORMATS {
        let mut doc = zip(&f.members());
        let heads: Vec<usize> = (0..doc.len() - 4)
            .filter(|&i| doc[i..].starts_with(b"PK\x01\x02"))
            .collect();
        for &h in &heads {
            doc[h + 42..h + 46].fill(0);
        }
        b.refused(f, "shared data", &doc, "share compressed data");
    }
}

#[test]
fn nesting_depth() {
    let b = Bench::new("depth", 1024);
    for f in &FORMATS {
        for depth in [600, 200_000] {
            let deep = "<a>".repeat(depth) + &"</a>".repeat(depth);
            let nested = |s: &str| {
                let at = s.rfind("</").unwrap();
                format!("{}{deep}{}", &s[..at], &s[at..])
            };
            for (name, _) in f
                .members()
                .iter()
                .filter(|m| m.0.ends_with(".xml") || m.0.ends_with(".rels"))
            {
                let messages = b.all(
                    f,
                    &format!("depth {depth} of {name}"),
                    &f.with_part(name, nested),
                );
                // xlsx read notes the sheet it leaves out and succeeds.
                if name == f.part && f.name != "xlsx" {
                    assert!(
                        messages.iter().any(|m| m.contains("512")),
                        "{}: {messages:?}",
                        f.name
                    );
                }
            }
        }
        // The deepest nesting allowed, of an element the readers walk into.
        let per = f.nest.0.matches('<').count() - f.nest.0.matches("/>").count();
        for depth in [500 / per, 505 / per] {
            let deep = f.nest.0.repeat(depth) + &f.nest.1.repeat(depth);
            b.all(
                f,
                "deepest",
                &f.with_part(f.part, |s| {
                    let at = s.rfind("</").unwrap();
                    let at = s[..at].rfind("</").unwrap_or(at);
                    format!("{}{deep}{}", &s[..at], &s[at..])
                }),
            );
        }
    }
}

/// Entities are never expanded, and nothing outside is fetched.
#[test]
fn entities() {
    let b = Bench::new("entities", 1024);
    let mut bomb = String::from("<!DOCTYPE x [<!ENTITY a0 \"aaaaaaaaaa\">");
    for i in 1..12 {
        bomb += &format!("<!ENTITY a{i} \"{}\">", format!("&a{};", i - 1).repeat(10));
    }
    bomb += "<!ENTITY f SYSTEM \"file:///etc/passwd\">]>";
    for f in &FORMATS {
        for entity in ["a11", "f"] {
            let doc = f.with(|s| {
                let root = s.find("?>").map_or(0, |i| i + 2);
                let end = s.rfind("</").unwrap();
                format!(
                    "{}{bomb}{}&{entity};{}",
                    &s[..root],
                    &s[root..end],
                    &s[end..]
                )
            });
            let messages = b.all(f, "entity", &doc);
            assert!(
                !messages.is_empty() || f.name == "xlsx",
                "{}: every command succeeds",
                f.name
            );
        }
    }
}

/// A package cut anywhere, with a damaged byte, and with members that lie
/// about their method, sizes, checksum and place.
fn damaged_archives(name: &str) {
    let f = FORMATS.iter().find(|f| f.name == name).unwrap();
    let doc = zip(&f.members());
    // Each case is what was done and the bytes, and whether all must fail.
    let mut cases: Vec<(String, Vec<u8>, bool)> = Vec::new();
    for i in 0..=24 {
        let cut = &doc[..doc.len() * i / 25];
        cases.push((format!("cut to {} bytes", cut.len()), cut.to_vec(), true));
    }
    for h in (0..doc.len() - 4).filter(|&i| doc[i..].starts_with(b"PK\x01\x02")) {
        // The method, the checksum, both sizes, the flags and the offset.
        for (at, n) in [(10, 2), (16, 4), (20, 4), (24, 4), (8, 2), (42, 4)] {
            for v in [0x00, 0x7f, 0xff] {
                let mut bad = doc.clone();
                bad[h + at..h + at + n].fill(v);
                cases.push((
                    format!("header {h} field {at} filled with {v:#x}"),
                    bad,
                    false,
                ));
            }
        }
    }
    for i in 0..40 {
        let mut bad = doc.clone();
        let at = doc.len() * i / 40;
        bad[at] ^= 0x55;
        cases.push((format!("byte {at} changed"), bad, false));
    }
    let next = AtomicUsize::new(0);
    std::thread::scope(|s| {
        for worker in 0..4 {
            let (cases, next) = (&cases, &next);
            s.spawn(move || {
                let b = Bench::new(&format!("{name}{worker}"), 1024);
                while let Some((what, bad, all)) = cases.get(next.fetch_add(1, Ordering::Relaxed)) {
                    let failed = b.all(f, what, bad).len();
                    // docx validate reports the damage as its result.
                    assert!(
                        !all || failed == f.commands.len() - usize::from(f.name == "docx"),
                        "{what}: {failed} fail"
                    );
                }
            });
        }
    });
}

#[test]
fn damaged_docx() {
    damaged_archives("docx");
}

#[test]
fn damaged_pptx() {
    damaged_archives("pptx");
}

#[test]
fn damaged_xlsx() {
    damaged_archives("xlsx");
}

#[test]
fn damaged_vsdx() {
    damaged_archives("vsdx");
}

/// A part that is not UTF-8 is saved as it was when the edit is elsewhere,
/// or the edit is refused: no other text is ever written for it.
#[test]
fn bytes_that_are_not_text() {
    let b = Bench::new("bytes", 1024);
    let mut saved = 0;
    for f in &FORMATS {
        let apply = f.commands.iter().find(|c| c[0] == "apply").unwrap();
        for (i, (name, _)) in f
            .members()
            .iter()
            .enumerate()
            .filter(|(_, m)| m.0.ends_with(".xml") || m.0.ends_with(".rels"))
        {
            let mut all = f.members();
            let at = all[i]
                .1
                .windows(2)
                .rposition(|w| w == b"</" || w == b"/>")
                .unwrap();
            let at = if all[i].1[at] == b'/' {
                all[i].1.len()
            } else {
                at
            };
            all[i].1.splice(at..at, *b"<!--\xff\xc3-->");
            let one = Format {
                commands: std::slice::from_ref(apply),
                ..*f
            };
            let _ = std::fs::remove_file(b.dir.join(format!("out.{}", f.name))); // none yet
            if b.all(&one, &format!("bytes in {name}"), &zip(&all))
                .is_empty()
            {
                let out = std::fs::read(b.dir.join(format!("out.{}", f.name)));
                let out = out.unwrap_or_else(|e| panic!("{} {name}: nothing written: {e}", f.name));
                let out = Reader::new(Rc::new(out)).unwrap();
                let part = out
                    .file
                    .iter()
                    .find(|m| m.header.name_str() == *name)
                    .unwrap();
                assert!(
                    part.read_all().unwrap() == all[i].1,
                    "{}: {name} was changed",
                    f.name
                );
                saved += 1;
            }
        }
    }
    assert!(saved >= FORMATS.len(), "only {saved} edits were saved");
}
