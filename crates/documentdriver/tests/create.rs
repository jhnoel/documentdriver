//! `create` is one command in every format: a new document, with a plan
//! applied to it when one is given (docs/contract.md, create).
use gostd::json::Value;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

/// A directory of the test's own.
fn dir(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("create-{name}-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// The program's exit code and its result or errors for args, run in dir
/// with stdin.
fn run(dir: &Path, args: &[&str], stdin: &str) -> (i32, Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_documentdriver"))
        .args(args)
        .current_dir(dir)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    // A command that reads no stdin may have ended before this.
    let _ = child.stdin.take().unwrap().write_all(stdin.as_bytes());
    let out = child.wait_with_output().unwrap();
    let text = if out.status.success() {
        out.stdout
    } else {
        out.stderr
    };
    let value = gostd::json::parse(&text)
        .unwrap_or_else(|e| panic!("{args:?}: {e}: {}", String::from_utf8_lossy(&text)));
    (out.status.code().unwrap(), value)
}

/// What v has at path, keys and positions joined by dots; null for nothing.
fn at(v: &Value, path: &str) -> Value {
    path.split('.').fold(v.clone(), |v, key| {
        let member = v.as_object().and_then(|o| o.get(key));
        let item = || v.as_array()?.get(key.parse::<usize>().ok()?);
        member.or_else(item).cloned().unwrap_or(Value::Null)
    })
}

/// Whether v has key.
fn has(v: &Value, key: &str) -> bool {
    v.as_object().is_some_and(|o| o.contains_key(key))
}

/// The text v has at path, "" for none.
fn text(v: &Value, path: &str) -> String {
    at(v, path).as_str().unwrap_or_default().to_string()
}

/// The code and path of the first error of a refusal.
fn refusal(v: &Value) -> (String, String) {
    (text(v, "errors.0.code"), text(v, "errors.0.path"))
}

/// A plan of each format that changes its blank document.
const PLANS: [(&str, &str); 4] = [
    (
        "docx",
        r#"{"ops":[{"op":"paragraph.replace","at":"00000001","html":"<p>First</p>"},{"op":"paragraph.insert","at":"00000001","position":"after","html":"Second","as":"p"}]}"#,
    ),
    (
        "pptx",
        r#"{"ops":[{"op":"slide.add","layout":"slideLayout1","as":"p"}]}"#,
    ),
    ("vsdx", r#"{"ops":[{"op":"page.add","name":"Two"}]}"#),
    (
        "xlsx",
        r#"{"ops":[{"op":"sheet.add","name":"Two","as":"p"}]}"#,
    ),
];

/// The edit result without base, in every format, with a plan and without:
/// its lists are there when they are empty.
#[test]
fn the_result_is_the_edit_result() {
    let dir = dir("result");
    for (format, plan) in PLANS {
        let name = format!("new.{format}");
        for planned in [false, true] {
            let mut args = vec![format, "create", "-o", &name];
            if planned {
                args.push("-");
            }
            let (code, v) = run(&dir, &[&args[..], &["--dry-run"]].concat(), plan);
            assert_eq!(code, 0, "{format}: {v:?}");
            assert!(
                !dir.join(&name).exists(),
                "{format}: a dry run writes nothing"
            );
            assert!(
                at(&v, "dry_run").as_bool().unwrap() && !has(&v, "new_base"),
                "{format}"
            );
            // An existing file is replaced.
            std::fs::write(dir.join(&name), "old").unwrap();
            let (code, v) = run(&dir, &args, plan);
            assert_eq!(code, 0, "{format}: {v:?}");
            assert_eq!(text(&v, "saved"), &name[..], "{format}");
            assert!(!has(&v, "base") && !has(&v, "unchanged"), "{format}: {v:?}");
            assert_eq!(at(&v, "dry_run").as_bool(), Some(false), "{format}");
            for list in ["changed", "deleted", "hazards", "parts"] {
                let n = at(&v, list)
                    .as_array()
                    .unwrap_or_else(|| panic!("{format} {list}: {v:?}"))
                    .len();
                // Without a plan a deck has a title slide, which it lists.
                let full = (planned || format == "pptx") && ["changed", "parts"].contains(&list);
                assert_eq!(n > 0, full, "{format} {list}: {v:?}");
            }
            assert!(at(&v, "aliases").as_object().is_some(), "{format}: {v:?}");
            let (code, read) = run(&dir, &[format, "read", &name], "");
            assert_eq!(code, 0, "{format}: {read:?}");
            assert_eq!(text(&read, "base"), text(&v, "new_base"), "{format}");
            std::fs::remove_file(dir.join(&name)).unwrap();
        }
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// The document is new, so a plan that names a base is refused, and -o is
/// needed; a dry run of docx create, which writes nothing, needs none.
#[test]
fn what_create_refuses() {
    let dir = dir("refused");
    let base = format!("sha256:{}", "0".repeat(64));
    for (format, plan) in PLANS {
        let out = format!("new.{format}");
        let plan = plan.replacen('{', &format!(r#"{{"base":"{base}","#), 1);
        let (code, v) = run(&dir, &[format, "create", "-", "-o", &out], &plan);
        assert_eq!(
            (code, refusal(&v)),
            (1, ("invalid_plan".into(), "base".into())),
            "{format}: {v:?}"
        );
        let (code, v) = run(&dir, &[format, "create", "--dry-run"], "");
        if format == "docx" {
            assert_eq!(code, 0, "{v:?}");
        } else {
            assert_eq!(
                (code, refusal(&v)),
                (2, ("usage".into(), "-o".into())),
                "{format}: {v:?}"
            );
        }
        let (code, v) = run(&dir, &[format, "create"], "");
        assert_eq!(
            (code, refusal(&v)),
            (2, ("usage".into(), "-o".into())),
            "{format}: {v:?}"
        );
        assert!(!dir.join(&out).exists());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}

/// docx create takes the body as HTML and then the plan. Without
/// change_mode the plan is direct; contents counts what the document holds.
#[test]
fn a_document_from_html_and_a_plan() {
    let dir = dir("docx");
    let pixel = "iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==";
    let html = format!(
        r#"<p>One</p><table><tr><td>a</td><td>b</td></tr></table><p><img src="data:image/png;base64,{pixel}" alt="x"></p>"#
    );
    std::fs::write(dir.join("doc.html"), html).unwrap();
    let ops = r#""ops":[{"op":"text.replace","at":"table:1/row:1/cell:2","select":"b","with":"c"},{"op":"table.insert","at":"table:1/row:1/cell:1","position":"before","rows":1,"columns":1}]"#;
    let args = [
        "docx", "create", "-", "--html", "doc.html", "-o", "new.docx",
    ];
    let (code, v) = run(&dir, &args, &format!("{{{ops}}}"));
    assert_eq!(code, 0, "{v:?}");
    assert_eq!(text(&v, "change_mode"), "direct");
    let counts =
        ["paragraphs", "tables", "pictures"].map(|k| at(&v, &format!("contents.{k}")).as_f64());
    assert_eq!(counts, [Some(5.0), Some(2.0), Some(1.0)], "{v:?}");
    let (_, read) = run(&dir, &["docx", "read", "new.docx"], "");
    assert!(text(&read, "markup").contains(">c<"), "{read:?}");

    // The body from stdin, and the plan's own change mode.
    let (code, v) = run(
        &dir,
        &["docx", "create", "--html", "-", "-o", "new.docx"],
        "<p>a</p>",
    );
    assert_eq!(
        (code, at(&v, "contents.paragraphs").as_f64()),
        (0, Some(1.0)),
        "{v:?}"
    );
    let track = format!(
        r#"{{"author":"Ann","change_mode":"track",{}}}"#,
        ops.split(",{\"op\":\"table").next().unwrap().to_owned() + "]"
    );
    let (code, v) = run(&dir, &args, &track);
    assert_eq!((code, &text(&v, "change_mode")[..]), (0, "track"), "{v:?}");

    for (args, stdin, want) in [
        (
            &["docx", "create", "-", "--html", "-", "-o", "x.docx"][..],
            "",
            (2, "usage", "--html"),
        ),
        // HTML where the plan goes.
        (
            &["docx", "create", "doc.html", "-o", "x.docx"],
            "",
            (2, "usage", ""),
        ),
        (
            &["docx", "create", "--html", "none.html", "-o", "x.docx"],
            "",
            (1, "io", "--html"),
        ),
        (
            &["docx", "create", "--html", "-", "-o", "x.docx"],
            "<p>a<foo></p>",
            (1, "invalid_operation", "html"),
        ),
    ] {
        let (code, v) = run(&dir, args, stdin);
        let (c, p) = refusal(&v);
        assert_eq!((code, c.as_str(), p.as_str()), want, "{args:?}: {v:?}");
        assert!(!dir.join("x.docx").exists());
    }
    std::fs::remove_dir_all(&dir).unwrap();
}
