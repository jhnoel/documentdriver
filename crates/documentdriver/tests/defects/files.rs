//! The program, the formats and copies of packages with changed parts.
use crate::testdeck_test::{temp_dir, temp_file, testdata};
use gostd::json::{self, Value};
use std::collections::BTreeMap;
use std::path::Path;
use std::process::Command;

/// Done is a finished run of the program.
pub struct Done {
    pub code: i32,
    pub stdout: String,
    pub stderr: String,
}

/// Fault is the one error of a failed command.
#[derive(Debug)]
pub struct Fault {
    pub code: String,
    pub path: String,
    pub message: String,
    pub detail: String,
}

/// run_in runs the program with args, in dir when it is not empty.
pub fn run_in(dir: &str, args: &[&str]) -> Done {
    let mut c = Command::new(env!("CARGO_BIN_EXE_documentdriver"));
    if !dir.is_empty() {
        c.current_dir(dir);
    }
    let out = c
        .args(args)
        .env("DD_SOFFICE", "/nonexistent")
        .env("PPTX_SOFFICE", "/nonexistent")
        .output()
        .unwrap();
    let text = |b: Vec<u8>| String::from_utf8(b).unwrap();
    Done {
        code: out.status.code().unwrap_or(-1),
        stdout: text(out.stdout),
        stderr: text(out.stderr),
    }
}

/// ok runs the program with args, which must succeed, and returns its
/// stdout, which holds no internal error prefix.
pub fn ok(what: &str, args: &[&str]) -> String {
    let d = run_in("", args);
    assert!(
        d.code == 0 && d.stderr.is_empty(),
        "{what}: {args:?}: exit {} {}",
        d.code,
        d.stderr
    );
    explained(what, &d.stdout);
    d.stdout
}

/// fails runs the program with args, which must exit 1 with nothing on
/// stdout and one error, which holds no internal error prefix.
pub fn fails(what: &str, args: &[&str]) -> Fault {
    fails_in(what, "", args)
}

/// fails_in is fails in the directory dir.
pub fn fails_in(what: &str, dir: &str, args: &[&str]) -> Fault {
    let d = run_in(dir, args);
    assert!(
        d.code == 1 && d.stdout.is_empty(),
        "{what}: {args:?}: exit {} {}{}",
        d.code,
        d.stdout,
        d.stderr
    );
    explained(what, &d.stderr);
    let v = json::parse(d.stderr.as_bytes()).unwrap();
    let [e] = v.get("errors").and_then(Value::as_array).unwrap() else {
        panic!("{what}: {args:?}: {}", d.stderr)
    };
    Fault {
        code: field(e, "code"),
        path: field(e, "path"),
        message: field(e, "message"),
        detail: field(e, "detail"),
    }
}

/// field is the string v has at key, "" for none.
pub fn field(v: &Value, key: &str) -> String {
    v.get(key)
        .and_then(Value::as_str)
        .unwrap_or_default()
        .to_string()
}

/// notes are the notes of a read, each as its place and reason.
pub fn notes(read: &str) -> Vec<(String, String)> {
    let v = json::parse(read.as_bytes()).unwrap();
    let notes = v.get("notes").and_then(Value::as_array).unwrap_or_default();
    notes
        .iter()
        .map(|n| (field(n, "at"), field(n, "reason")))
        .collect()
}

/// explained fails when s holds the start of one of the engine's error
/// chains (a package prefix, the tokenizer's offset form), which an agent
/// never sees.
fn explained(what: &str, s: &str) {
    for p in ["opc:", "zip:", "tree:", "edit:", "xml: line", "(offset "] {
        assert!(!s.contains(p), "{what}: carries {p:?}: {s}");
    }
}

/// Format is one of the four formats and the plans the checks use.
pub struct Format {
    pub name: &'static str,
    /// base makes the document the checks change.
    pub base: fn() -> String,
    /// The main part, what a message calls it, and its root element.
    pub main: (&'static str, &'static str, &'static str),
    /// A plan that registers no part, for a document of base.
    pub edit: fn(&str) -> String,
    /// A plan that leaves the core properties alone.
    pub other: &'static str,
    /// What read shows of the document whatever its core properties are.
    pub shows: &'static str,
    /// A part that document.set_properties does not touch.
    pub untouched: &'static str,
}

pub const FORMATS: [Format; 4] = [
    Format {
        name: "docx",
        base: || {
            created(
                "docx",
                &[
                    "create",
                    "--html",
                    &temp_file("body.html", b"<p>Hello body</p>"),
                ],
            )
        },
        main: ("word/document.xml", "document", "document"),
        edit: |base| {
            let read = ok("base", &["docx", "read", base, "--ids"]);
            let (_, id) = read.split_once(r#"<p id=\""#).expect("a paragraph's id");
            format!(
                r#"{{"change_mode":"direct","ops":[{{"op":"text.replace","at":"{}","select":"Hello","with":"Howdy"}}]}}"#,
                &id[..8]
            )
        },
        other: r#"{"change_mode":"direct","ops":[{"op":"document.set_even_odd_headers","even_and_odd":true}]}"#,
        shows: "Hello body",
        untouched: "word/settings.xml",
    },
    Format {
        name: "pptx",
        base: crate::testdeck_test::minimal,
        main: ("ppt/presentation.xml", "presentation", "presentation"),
        edit: |_| r#"{"ops":[{"op":"object.move","at":"slide1/s2","dx":1}]}"#.into(),
        other: r#"{"ops":[{"op":"slide.duplicate","at":"slide1"}]}"#,
        shows: r#""slide1""#,
        untouched: "ppt/slides/slide1.xml",
    },
    Format {
        name: "xlsx",
        base: || created("xlsx", &["create", "--empty"]),
        main: ("xl/workbook.xml", "workbook", "workbook"),
        edit: |_| r#"{"ops":[{"op":"cell.set","at":"Sheet1!B1","value":5}]}"#.into(),
        other: r#"{"ops":[{"op":"cell.set","at":"Sheet1!A1","value":1}]}"#,
        shows: r#""Sheet1""#,
        untouched: "xl/worksheets/sheet1.xml",
    },
    Format {
        name: "vsdx",
        base: drawing,
        main: ("visio/document.xml", "Visio document", "VisioDocument"),
        edit: |_| r#"{"ops":[{"op":"object.move","at":"page0/s1","dx":1}]}"#.into(),
        other: r#"{"ops":[{"op":"page.add","name":"P2"}]}"#,
        shows: r#""Page-1""#,
        untouched: "visio/windows.xml",
    },
];

impl Format {
    /// plan is the path of a new plan file holding text.
    pub fn plan(&self, text: &str) -> String {
        temp_file("plan.json", text.as_bytes())
    }

    /// set_title is the path of a plan that sets the document's title.
    pub fn set_title(&self, title: &str) -> String {
        let mode = if self.name == "docx" {
            r#""change_mode":"direct","#
        } else {
            ""
        };
        self.plan(&format!(
            r#"{{{mode}"ops":[{{"op":"document.set_properties","title":"{title}"}}]}}"#
        ))
    }

    /// titled is a document of the format with core properties.
    pub fn titled(&self) -> String {
        // The drawing's own fixture names no page Page-1.
        let base = if self.name == "vsdx" {
            created("vsdx", &["create", "--empty"])
        } else {
            (self.base)()
        };
        let out = self.out();
        ok(
            "a title",
            &[
                self.name,
                "apply",
                &base,
                &self.set_title("Old"),
                "-o",
                &out,
            ],
        );
        out
    }

    /// out is the path of a file that does not exist yet.
    pub fn out(&self) -> String {
        format!("{}/out.{}", temp_dir(), self.name)
    }
}

/// created is the document args make.
fn created(format: &str, args: &[&str]) -> String {
    let out = format!("{}/base.{format}", temp_dir());
    ok("create", &[&[format], args, &["-o", &out]].concat());
    out
}

/// drawing is the fixture v1-minimal of testdata/vsdx: one page with one
/// shape and no core properties.
pub fn drawing() -> String {
    let root = testdata().join("vsdx");
    let mut members = BTreeMap::new();
    for (file, name) in [
        ("document.xml", "visio/document.xml"),
        ("app.xml", "docProps/app.xml"),
    ] {
        members.insert(
            name.to_string(),
            std::fs::read(root.join("common").join(file)).unwrap(),
        );
    }
    collect(&root.join("v1-minimal"), "", &mut members);
    written("drawing.vsdx", &members)
}

/// collect adds the files under dir, by their names relative to it.
fn collect(dir: &Path, prefix: &str, members: &mut BTreeMap<String, Vec<u8>>) {
    for e in std::fs::read_dir(dir).unwrap_or_else(|e| panic!("{}: {e}", dir.display())) {
        let e = e.unwrap();
        let name = format!("{prefix}{}", e.file_name().to_str().unwrap());
        if e.path().is_dir() {
            collect(&e.path(), &format!("{name}/"), members);
        } else if !name.ends_with(".md") {
            members.insert(name, std::fs::read(e.path()).unwrap());
        }
    }
}

/// written is the path of a new package of members, in name order.
fn written(name: &str, members: &BTreeMap<String, Vec<u8>>) -> String {
    let b = opc::build_zip_of(members.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).unwrap();
    temp_file(name, &b)
}

/// parts are the parts of the package at path, by their zip names.
pub fn parts(path: &str) -> BTreeMap<String, Vec<u8>> {
    let all = laws::parts(path).unwrap();
    all.into_iter()
        .map(|(n, b)| (n.trim_start_matches('/').to_string(), b))
        .collect()
}

/// changed is a copy of the package at src with the parts named (zip names)
/// replaced or added, or removed for None. The bytes need not be well
/// formed.
pub fn changed(src: &str, over: &[(&str, Option<&str>)]) -> String {
    let mut members = parts(src);
    for (name, body) in over {
        match body {
            Some(b) => drop(members.insert(name.to_string(), b.as_bytes().to_vec())),
            None => drop(
                members
                    .remove(*name)
                    .unwrap_or_else(|| panic!("{src} has no {name}")),
            ),
        }
    }
    written(
        Path::new(src).file_name().unwrap().to_str().unwrap(),
        &members,
    )
}

/// Damage is how damaged breaks a zip member.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Damage {
    /// A wrong checksum in the central directory: reading the member fails,
    /// copying its raw entry does not.
    Checksum,
    /// A broken signature of the local header: neither works.
    Header,
    /// A local header whose lengths put the data at the end of the file,
    /// where only so many of its bytes are.
    Cut(usize),
}

/// damaged is a copy of the zip at src with the member name broken as how
/// says, and every other byte src's.
pub fn damaged(src: &str, name: &str, how: Damage) -> String {
    let mut b = std::fs::read(src).unwrap();
    let u32_at = |b: &[u8], i: usize| u32::from_le_bytes(b[i..i + 4].try_into().unwrap());
    let is_entry = |i: &usize| {
        b[*i..].starts_with(b"PK\x01\x02")
            && b[*i + 46..].starts_with(name.as_bytes())
            && usize::from(b[*i + 28]) == name.len()
    };
    let i = (0..b.len() - 46)
        .find(is_entry)
        .unwrap_or_else(|| panic!("{src} has no member {name}"));
    match how {
        Damage::Checksum => {
            let sum = !u32_at(&b, i + 16);
            b[i + 16..i + 20].copy_from_slice(&sum.to_le_bytes());
        }
        Damage::Header => {
            let at = u32_at(&b, i + 42) as usize;
            b[at..at + 4].copy_from_slice(b"XXXX");
        }
        Damage::Cut(left) => {
            let at = u32_at(&b, i + 42) as usize;
            assert!(left < u32_at(&b, i + 20) as usize, "{name} is not cut");
            let skip = b.len() - left - at - 30;
            let (name, extra) = (skip.min(0xffff), skip - skip.min(0xffff));
            b[at + 26..at + 28].copy_from_slice(&(name as u16).to_le_bytes());
            b[at + 28..at + 30].copy_from_slice(&u16::try_from(extra).unwrap().to_le_bytes());
        }
    }
    temp_file(Path::new(src).file_name().unwrap().to_str().unwrap(), &b)
}
