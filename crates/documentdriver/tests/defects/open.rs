//! Files that do not open, and content types streams with defects.
use crate::files::*;
use crate::testdeck_test::{temp_dir, temp_file};
use std::path::Path;

const TYPES: &str = "[Content_Types].xml";
const RELS: &str = "_rels/.rels";
const RELS_OPEN: &str =
    r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">"#;

/// Case is one file the program cannot open: read and apply both give one
/// invalid_document error, with no path, whose message is this one, or
/// starts with it when it ends in "(line " or ": ".
pub struct Case {
    pub name: &'static str,
    pub file: String,
    pub message: String,
}

/// case is a Case.
fn case(name: &'static str, file: String, message: impl Into<String>) -> Case {
    Case {
        name,
        file,
        message: message.into(),
    }
}

/// The failures the formats word alike: a text file, an OLE compound file (a
/// legacy binary or an encrypted file) and a zip of 20,001 entries.
fn package_cases(ext: &str) -> Vec<Case> {
    let names: Vec<String> = (0..20001).map(|i| format!("x/{i}.xml")).collect();
    let many = opc::build_zip_of(names.iter().map(|n| (n.as_str(), &b"<a/>"[..]))).unwrap();
    let file = |name: &str, b: &[u8]| temp_file(&format!("{name}.{ext}"), b);
    vec![
        case(
            "text file",
            file("text", b"not a package, just text\n"),
            "the file is not a zip package",
        ),
        case(
            "compound file",
            file("compound", &compound()),
            "the file is not a zip package but an OLE compound file: a legacy binary Office file, or an encrypted or password-protected one",
        ),
        case(
            "20,001 entries",
            file("many", &many),
            "the package exceeds a safety limit: 20001 zip entries (limit 20000)",
        ),
    ]
}

/// compound is the start of an OLE compound file.
fn compound() -> Vec<u8> {
    let mut b = vec![0xD0, 0xCF, 0x11, 0xE0, 0xA1, 0xB1, 0x1A, 0xE1];
    b.resize(512, 0);
    b
}

/// The failures of the main part of f's document.
fn main_part_cases(f: &Format) -> Vec<Case> {
    let src = (f.base)();
    let (part, kind, root) = f.main;
    let with = |name: &str, body: &str| changed(&src, &[(name, Some(body))]);
    let (two, rel) = two_main_rels(&src, part);
    let rels = String::from_utf8(parts(&src).remove(RELS).unwrap()).unwrap();
    vec![
        case(
            "no main relationship",
            with(RELS, &format!("{RELS_OPEN}</Relationships>")),
            format!("the package has no {kind} part"),
        ),
        case(
            "relationships not well formed",
            with(RELS, "<Relationships"),
            "/_rels/.rels is not well-formed XML (line ",
        ),
        case(
            "relationships under another root",
            with(RELS, &rels.replace("Relationships", "Types")),
            "/_rels/.rels has the root Types, not Relationships",
        ),
        case(
            "relationships in another namespace",
            with(RELS, &rels.replace("package/2006/relationships\">", "x\">")),
            "/_rels/.rels has a root outside the namespace of package relationships",
        ),
        case(
            "two main relationships",
            with(RELS, &two),
            format!("the package has 2 {rel} relationships; it may have one"),
        ),
        case(
            "main part missing",
            changed(&src, &[(part, None)]),
            format!(
                "the package has no {kind} part: its relationship names /{part}, which is not in the package"
            ),
        ),
        case(
            "main part not well formed",
            with(part, "<a"),
            format!("/{part} is not well-formed XML (line 1: "),
        ),
        case(
            "main part under another root",
            with(part, "<x/>"),
            format!("/{part} has no {root} root"),
        ),
    ]
}

/// two_main_rels is the package relationships of src with the one that
/// targets part given twice, under a second Id, and the last segment of its
/// type.
fn two_main_rels(src: &str, part: &str) -> (String, String) {
    let body = String::from_utf8(parts(src).remove(RELS).unwrap()).unwrap();
    let doc = ooxml_tree::parse(body.as_bytes()).unwrap();
    let is_main = |e: &ooxml_tree::Node| {
        e.attr("Target")
            .is_some_and(|t| t.trim_start_matches('/') == part)
    };
    let main = doc
        .root()
        .unwrap()
        .elements_seq()
        .find(is_main)
        .expect("the main relationship");
    let raw = String::from_utf8(main.bytes().to_vec()).unwrap();
    let id = main.attr("Id").unwrap();
    let again = raw.replacen(&format!("Id=\"{id}\""), &format!("Id=\"{id}Again\""), 1);
    assert_ne!(again, raw, "a second Id");
    let kind = main
        .attr("Type")
        .unwrap()
        .rsplit('/')
        .next()
        .unwrap()
        .to_string();
    (body.replacen(&raw, &format!("{raw}{again}"), 1), kind)
}

/// check fails unless e is the error of c.
pub fn check(what: &str, c: &Case, e: &Fault) {
    let prefix = c.message.ends_with("(line ") || c.message.ends_with(": ");
    let same = if prefix {
        e.message.starts_with(&c.message)
    } else {
        e.message == c.message
    };
    let text = format!("{} {}", e.message, e.detail);
    assert!(
        e.code == "invalid_document" && e.path.is_empty() && same,
        "{what}: {}: {e:?}, want invalid_document {:?}",
        c.name,
        c.message
    );
    let dir = Path::new(&c.file).parent().unwrap().to_str().unwrap();
    for p in [
        "model:", "vsdx:", "pptx:", "docx:", "xlsx:", "read:", "apply:", dir,
    ] {
        assert!(
            !text.contains(p),
            "{what}: {}: carries {p:?}: {e:?}",
            c.name
        );
    }
}

/// Every way a file fails to open is invalid_document from read and apply,
/// in words the four formats share.
#[test]
fn open_failures() {
    for f in &FORMATS {
        let plan = f.plan(&(f.edit)(&(f.base)()));
        for c in package_cases(f.name).into_iter().chain(main_part_cases(f)) {
            check(f.name, &c, &fails(f.name, &[f.name, "read", &c.file]));
            check(
                f.name,
                &c,
                &fails(f.name, &[f.name, "apply", &c.file, &plan, "--dry-run"]),
            );
        }
    }
}

/// So are the failures only a deck's tests have, and every one from read
/// --slide and render.
#[test]
fn open_failures_of_decks() {
    let f = FORMATS.iter().find(|f| f.name == "pptx").unwrap();
    let with = |name: &str, body: &str| crate::deck_test::minimal_with(&[(name, body.as_bytes())]);
    let external = r#"<Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="http://example.com/p.xml" TargetMode="External"/>"#;
    let deep = "<a>".repeat(600) + &"</a>".repeat(600);
    let own = vec![
        case(
            "external relationship",
            with(RELS, &format!("{RELS_OPEN}{external}</Relationships>")),
            "the package has no presentation part",
        ),
        case(
            "presentation too deep",
            with("ppt/presentation.xml", &deep),
            "/ppt/presentation.xml is not well-formed XML (line 1: ",
        ),
    ];
    let (plan, png) = (f.plan(&(f.edit)("")), format!("{}/x.png", temp_dir()));
    for c in package_cases("pptx")
        .into_iter()
        .chain(main_part_cases(f))
        .chain(own)
    {
        for args in [
            &["pptx", "read", &c.file][..],
            &["pptx", "apply", &c.file, &plan, "--dry-run"],
            &["pptx", "read", &c.file, "--slide", "slide1"],
            &["pptx", "render", &c.file, "--slide", "slide1", "-o", &png],
        ] {
            check(args[1], &c, &fails(c.name, args));
        }
    }
}

/// The message names no directory whether the caller gave a relative or an
/// absolute path.
#[test]
fn open_errors_by_relative_path() {
    for f in &FORMATS {
        let (dir, plan) = (temp_dir(), f.set_title("T"));
        for (name, b, want) in [
            ("compound", compound(), "OLE compound file"),
            (
                "noise",
                b"not a package at all".to_vec(),
                "not a zip package",
            ),
        ] {
            let file = format!("{name}.{}", f.name);
            std::fs::write(format!("{dir}/{file}"), b).unwrap();
            for path in [file.clone(), format!("{dir}/{file}")] {
                for args in [
                    &[f.name, "read", &path][..],
                    &[f.name, "apply", &path, &plan, "--dry-run"],
                ] {
                    let e = fails_in(name, &dir, args);
                    let text = format!("{} {}", e.message, e.detail);
                    assert!(
                        e.code == "invalid_document" && text.contains(want) && !text.contains(&dir),
                        "{args:?}: {e:?}"
                    );
                }
            }
        }
    }
}

/// A document whose content types stream is missing, truncated or under
/// another root is read with a note; an edit that registers no part applies
/// and leaves the stream as it was; an operation that must register one is
/// unreadable_target.
#[test]
fn content_types_defects() {
    for f in &FORMATS {
        let src = (f.base)();
        let types = String::from_utf8(parts(&src).remove(TYPES).unwrap()).unwrap();
        let edit = f.plan(&(f.edit)(&src));
        let mut register = vec![f.set_title("T")];
        if f.name == "vsdx" {
            register.push(f.plan(r#"{"ops":[{"op":"page.add","name":"New"}]}"#));
        }
        for (name, body) in [
            ("missing", None),
            ("truncated", Some(&types[..types.len() / 2])),
            ("another root", Some(r#"<x xmlns="y"/>"#)),
        ] {
            let what = format!("{}: {name}", f.name);
            let file = changed(&src, &[(TYPES, body)]);
            let read = ok(&what, &[f.name, "read", &file]);
            assert!(
                notes(&read)
                    .iter()
                    .any(|(at, reason)| at.trim_start_matches('/') == TYPES && !reason.is_empty()),
                "{what}: no note: {read}"
            );
            let out = f.out();
            ok(&what, &[f.name, "apply", &file, &edit, "-o", &out]);
            assert_eq!(
                parts(&out).get(TYPES),
                parts(&file).get(TYPES),
                "{what}: apply changed the stream"
            );
            for plan in &register {
                let e = fails(&what, &[f.name, "apply", &file, plan, "--dry-run"]);
                assert!(
                    e.code == "unreadable_target" && e.path == "ops[0]",
                    "{what}: {e:?}"
                );
            }
        }
    }
}

/// The main part's relationships with a defect (not well formed, a second
/// root, another root) end every command alike, with a code of the contract;
/// docx reads the document and edits what needs none of them.
#[test]
fn main_part_relationships_with_defects() {
    for f in &FORMATS {
        let src = (f.base)();
        let (dir, file) = f.main.0.rsplit_once('/').unwrap();
        let name = format!("{dir}/_rels/{file}.rels");
        let body = String::from_utf8(parts(&src).remove(&name).unwrap()).unwrap();
        let edit = f.plan(&(f.edit)(&src));
        let register = f.plan(f.other);
        let docs = [
            "<Relationships".to_string(),
            format!("{body}<x/>"),
            body.replace("Relationships", "Types"),
        ]
        .map(|b| changed(&src, &[(&name, Some(&b))]));
        for (args, runs) in [
            (&["read"][..], f.name == "docx"),
            (&["apply", &edit, "--dry-run"], f.name == "docx"),
            (&["apply", &register, "--dry-run"], false),
        ] {
            let ends = docs.each_ref().map(|doc| {
                let mut all = vec![f.name, args[0], doc];
                all.extend(&args[1..]);
                let d = run_in("", &all);
                let what = format!("{}: {args:?}: {}{}", f.name, d.stdout, d.stderr);
                assert!(!what.contains("zip member is damaged"), "{what}");
                assert!(d.code == 0 || !runs, "{what}");
                if d.code == 0 {
                    return (String::new(), String::new());
                }
                let v = gostd::json::parse(d.stderr.as_bytes()).unwrap();
                let errors = v.get("errors").and_then(|e| e.as_array()).unwrap();
                let (code, path) = (field(&errors[0], "code"), field(&errors[0], "path"));
                let known = ["invalid_document", "unreadable_target"].contains(&code.as_str());
                assert!(known, "{what}");
                (code, path)
            });
            assert!(ends.iter().all(|e| *e == ends[0]), "{args:?}: {ends:?}");
        }
    }
}

/// Every vsdx command that opens a drawing gives a file that does not open
/// the same error.
#[test]
fn vsdx_commands_agree() {
    let f = FORMATS.iter().find(|f| f.name == "vsdx").unwrap();
    let png = format!("{}/x.png", temp_dir());
    for c in package_cases("vsdx").into_iter().chain(main_part_cases(f)) {
        for args in [
            &["vsdx", "read", &c.file, "--page", "page0"][..],
            &["vsdx", "find", &c.file, "a"],
            &["vsdx", "xml", &c.file, "page0/s1"],
            &[
                "vsdx",
                "media",
                &c.file,
                "/visio/media/image1.png",
                "-o",
                &png,
            ],
            &["vsdx", "render", &c.file, "--page", "page0", "-o", &png],
        ] {
            check(args[1], &c, &fails(c.name, args));
        }
    }
}
