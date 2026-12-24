//! Every key a command's result has is one its help page names.

use crate::result_keys::*;
use gostd::json::Value;
use std::collections::BTreeSet;
use std::rc::Rc;

/// A document with lists, tables, sections, headers, notes, an image, an
/// equation and a link.
const HTML: &str = concat!(
    r#"<section first-page></section><header><p>h</p></header><header first><p>f</p></header>"#,
    r#"<h1>Title</h1><p>a<footnote>n</footnote> <a href="https://a.example/">l</a> <equation display="inline">x</equation></p>"#,
    r#"<p><img src="data:image/gif;base64,R0lGODlhAQABAAAAACwAAAAAAQABAAA="></p>"#,
    r#"<table style="border:0.5pt solid #000000"><tr><td colspan=2>x</td></tr><tr><td rowspan=2>y</td><td>z</td></tr><tr><td>w</td></tr></table>"#,
    r#"<section></section><ol><li>i</li></ol>"#
);

/// keys adds the names of every key of v to out; what is under one of
/// opaque is not the tool's own vocabulary.
fn keys(v: &Value, opaque: &[&str], out: &mut BTreeSet<String>) {
    if let Some(o) = v.as_object() {
        for (k, v) in o {
            out.insert(k.to_string());
            if !opaque.contains(&k.as_str()) {
                keys(v, opaque, out);
            }
        }
    }
    for v in v.as_array().into_iter().flatten() {
        keys(v, opaque, out);
    }
}

/// The keys the commands share.
const SHARED: [cli::ResultKey; 3] = [cli::BASE, cli::NOTES, cli::TRUNCATED];

/// check fails when result v has a key that rows does not name.
fn check(command: &str, v: &Value, rows: &[Keys]) {
    let page: String = rows
        .iter()
        .flat_map(|r| r.iter())
        .map(|k| format!("{} {} ", k.name, k.doc))
        .collect();
    let words: BTreeSet<&str> = page
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    let mut found = BTreeSet::new();
    keys(
        v,
        &["properties", "shared_cell_properties", "styles"],
        &mut found,
    );
    // Every result of the program has it.
    found.remove("format");
    for k in found {
        assert!(
            words.contains(k.as_str()),
            "{command}: {k} is not in its help"
        );
    }
}

#[test]
fn help_names_every_key_read_and_find_print() {
    let input = Rc::new(docx_create::build(HTML).expect("builds"));
    let opt = crate::options();
    for kind in docx_read::KINDS {
        let res = docx_read::read(&input, kind, "", &opt).expect(kind);
        check(
            &format!("read --kind {kind}"),
            &res.object().into(),
            &[&SHARED, READ, READ_KINDS],
        );
    }
    let req = docx_read::FindRequest {
        query: String::new(),
        ignore_case: false,
        limit: 1,
    };
    let res = docx_read::find(&input, &req, &opt).expect("finds");
    check("find", &res.object().into(), &[&SHARED, FIND]);
}

/// run is the JSON a command line prints.
fn run(args: &[&str]) -> Value {
    let args: Vec<String> = args.iter().map(ToString::to_string).collect();
    let (mut out, mut err) = (Vec::new(), Vec::new());
    let code = crate::app("").run(&args, &mut out, &mut err);
    let err = String::from_utf8(err).expect("text");
    assert_eq!(code, cli::EXIT_OK, "{args:?}: {err}");
    gostd::json::parse(&out).expect("JSON")
}

/// count is how many items list key of v has.
fn count(v: &Value, key: &str) -> usize {
    v.get(key).and_then(Value::as_array).map_or(0, <[_]>::len)
}

#[test]
fn help_names_every_key_diff_validate_and_xml_print() {
    let dir = laws::TempDir::new();
    let file = |name: &str, bytes: &[u8]| {
        let path = dir.file(name);
        std::fs::write(&path, bytes).expect("writes");
        path
    };
    let empty = docx_create::build("<p>x</p>").expect("builds");
    let (a, b) = (file("a.docx", &empty), dir.file("b.docx"));
    std::fs::write(&b, docx_create::build(HTML).expect("builds")).expect("writes");
    let diff = run(&["diff", &a, &b]);
    assert!(count(&diff, "changed") > 3 && count(&diff, "deleted") > 0);
    // A changed unit is as read shows it.
    const HTML_KEY: Keys = &[cli::key("html", "")];
    check("diff", &diff, &[&SHARED, DIFF, READ, HTML_KEY]);

    let xml = run(&["xml", &a]);
    assert!(count(&xml, "parts") > 1);
    check("xml", &xml, &[&SHARED, XML]);

    // A bold that is no boolean, and a file that is no package.
    let mut parts = laws::parts(&a).expect("opens");
    let main = parts.get_mut("/word/document.xml").expect("a main part");
    let text = String::from_utf8(std::mem::take(main)).expect("text");
    *main = text
        .replacen("<w:r>", r#"<w:r><w:rPr><w:b w:val="x"/></w:rPr>"#, 1)
        .into_bytes();
    let members = parts
        .iter()
        .map(|(name, body)| (name.trim_start_matches('/'), &body[..]));
    let bad = file("bad.docx", &opc::build_zip_of(members).expect("zips"));
    for v in [
        run(&["validate", &bad, "--against", &a]),
        run(&["validate", &file("text.docx", b"text")]),
    ] {
        assert!(count(&v, "findings") > 0);
        check("validate", &v, &[&SHARED, VALIDATE]);
    }
}
