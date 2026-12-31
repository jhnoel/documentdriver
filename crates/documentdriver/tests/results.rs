//! What an edit result and a read say in every format alike: the form of a
//! hazard, part names with their leading slash, the count of parts left as
//! they were, and `id` for an entry's own address.
use gostd::json::{self, Value};
use std::path::{Path, PathBuf};
use std::process::Command;

/// A directory of its own under the temporary one, removed when dropped.
struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("results-{name}-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        Dir(dir)
    }

    /// run is the program's JSON (its errors when it fails) for args; a
    /// leading { marks the text of a plan, written to a file.
    fn run(&self, args: &[&str]) -> Value {
        let text = self.output(args);
        json::parse(text.as_bytes()).unwrap_or_else(|e| panic!("{e}: {text}"))
    }

    /// output is what the program prints for args, as run takes them.
    fn output(&self, args: &[&str]) -> String {
        let plan = self.0.join("plan.json");
        let args = args.iter().map(|a| {
            if a.starts_with('{') {
                std::fs::write(&plan, a).unwrap();
                "plan.json"
            } else {
                a
            }
        });
        let out = Command::new(env!("CARGO_BIN_EXE_documentdriver"))
            .args(args)
            .current_dir(&self.0)
            .output()
            .unwrap();
        let text = if out.status.success() {
            out.stdout
        } else {
            out.stderr
        };
        String::from_utf8(text).unwrap()
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        // A directory left behind harms nothing.
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A directory of the repository's testdata, by its path below it.
fn testdata(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../testdata");
    root.join(name)
}

/// The drawing whose members are the files below dir and those the vsdx
/// fixtures share.
fn drawing(dir: &Path) -> Vec<u8> {
    let common = |name: &str| std::fs::read(testdata("vsdx/common").join(name)).unwrap();
    let mut members = vec![
        ("docProps/app.xml".to_string(), common("app.xml")),
        ("visio/document.xml".to_string(), common("document.xml")),
    ];
    let mut dirs = vec![dir.to_path_buf()];
    while let Some(d) = dirs.pop() {
        for entry in std::fs::read_dir(d).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                dirs.push(path);
                continue;
            }
            let name = path.strip_prefix(dir).unwrap().to_str().unwrap();
            members.push((name.replace('\\', "/"), std::fs::read(&path).unwrap()));
        }
    }
    members.sort();
    opc::build_zip_of(members.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).unwrap()
}

fn text<'a>(v: &'a Value, key: &str) -> &'a str {
    v.get(key).and_then(Value::as_str).unwrap_or_default()
}

fn list<'a>(v: &'a Value, key: &str) -> &'a [Value] {
    v.get(key).and_then(Value::as_array).unwrap_or_default()
}

/// The keys of an object, sorted.
fn keys(v: &Value) -> Vec<&str> {
    v.as_object()
        .map(|o| o.keys().map(String::as_str).collect())
        .unwrap_or_default()
}

/// Every format counts the parts of the output whose bytes are the input's:
/// all of them after a plan that changes nothing, and with those it lists as
/// changed all of the output's when it adds none. A new document has no
/// input to count from.
#[test]
fn unchanged_counts_the_parts() {
    let dir = Dir::new("unchanged");
    std::fs::write(dir.0.join("in.html"), "<p>One.</p>").unwrap();
    dir.run(&["docx", "create", "--html", "in.html", "-o", "in.docx"]);
    for format in ["pptx", "vsdx", "xlsx"] {
        let made = dir.run(&[format, "create", "--empty", "-o", &format!("in.{format}")]);
        assert!(made.get("unchanged").is_none(), "{format}: {made:?}");
    }
    for format in ["docx", "pptx", "vsdx", "xlsx"] {
        let input = format!("in.{format}");
        let count = |r: &Value| {
            r.get("unchanged")
                .and_then(|u| u.get("parts"))
                .and_then(Value::as_f64)
                .map(|n| n as usize)
                .unwrap_or_else(|| panic!("{format}: no unchanged.parts: {r:?}"))
        };
        let set = |title: &str| {
            let direct = if format == "docx" {
                r#""change_mode":"direct","#
            } else {
                ""
            };
            let op = format!(r#"{{"op":"document.set_properties","title":"{title}"}}"#);
            dir.run(&[
                format,
                "apply",
                &input,
                &format!(r#"{{{direct}"ops":[{op}]}}"#),
            ])
        };
        // The first may add the part; then the same again, and another.
        set("One");
        let same = set("One");
        let all = count(&same);
        assert!(all > 3 && list(&same, "parts").is_empty(), "{same:?}");
        let other = set("Two");
        let parts = list(&other, "parts");
        assert!(!parts.is_empty(), "{other:?}");
        assert_eq!(count(&other) + parts.len(), all, "{other:?}");
        for part in parts {
            assert!(part.as_str().unwrap().starts_with('/'), "{other:?}");
        }
    }
}

/// A hazard is kind, at and new, then a reason and a detail; read lists it
/// without new.
#[test]
fn hazards_have_one_form() {
    let dir = Dir::new("hazards");
    dir.run(&["xlsx", "create", "--empty", "-o", "in.xlsx"]);
    let made = dir.run(&[
        "xlsx",
        "apply",
        "in.xlsx",
        r#"{"ops":[{"op":"cell.set","at":"Sheet1!A1","value":"=1+1"}]}"#,
    ]);
    let hazard = &list(&made, "hazards")[0];
    assert_eq!(keys(hazard), ["at", "detail", "kind", "new"]);
    assert_eq!(
        (text(hazard, "kind"), text(hazard, "at")),
        ("stale_values", "document")
    );

    let glue = drawing(&testdata("vsdx/v5-glue"));
    std::fs::write(dir.0.join("in.vsdx"), glue).unwrap();
    let page = dir.run(&["vsdx", "read", "in.vsdx", "--page", "page0"]);
    let find = |kind: &str| {
        list(&page, "hazards")
            .iter()
            .find(|h| text(h, "kind") == kind)
            .unwrap_or_else(|| panic!("no {kind}: {page:?}"))
    };
    let stale = find("stale_connector");
    assert_eq!(keys(stale), ["at", "detail", "kind", "reason"], "{page:?}");
    assert_eq!(
        (text(stale, "kind"), text(stale, "reason")),
        ("stale_connector", "off_site")
    );

    // The entry of a connector is the connector's.
    let connection = &list(&page, "connections")[0];
    assert!(
        text(connection, "id").starts_with("page0/s"),
        "{connection:?}"
    );
    assert!(connection.get("connector").is_none(), "{connection:?}");
}

/// A part is named with its leading slash where it is shown; an argument may
/// leave it out, and may be in any case.
#[test]
fn part_names_have_their_slash() {
    let dir = Dir::new("parts");
    std::fs::write(dir.0.join("in.html"), "<p>One.</p>").unwrap();
    dir.run(&["docx", "create", "--html", "in.html", "-o", "in.docx"]);
    let xml = |part: &str| dir.output(&["docx", "xml", "in.docx", part]);
    let document = xml("/word/document.xml");
    assert!(document.starts_with("<?xml"), "{document}");
    for spelling in ["word/document.xml", "/Word/Document.XML"] {
        assert_eq!(xml(spelling), document);
    }

    dir.run(&[
        "docx",
        "apply",
        "in.docx",
        r#"{"change_mode":"direct","ops":[{"op":"header.set","at":"section:1","kind":"default","html":"<p>Head</p>"}]}"#,
    ]);
    let read = dir.run(&["docx", "read", "in.docx"]);
    let shown = format!("{read:?}");
    assert!(shown.contains("/word/header1.xml"), "{shown}");
    assert!(!shown.contains("\"word/"), "{shown}");
}
