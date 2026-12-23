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

/// check fails when result v has a key that rows does not name.
fn check(command: &str, v: &Value, rows: &[Keys]) {
    let page: String = rows
        .iter()
        .flat_map(|r| r.iter())
        .map(|(k, text)| format!("{k} {text} "))
        .collect();
    let words: BTreeSet<&str> = page
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .collect();
    let mut found = BTreeSet::new();
    keys(v, &["properties", "cell_properties", "styles"], &mut found);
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
            &[READ, READ_KINDS],
        );
    }
    let req = docx_read::FindRequest {
        query: String::new(),
        ignore_case: false,
        limit: 1,
    };
    let res = docx_read::find(&input, &req, &opt).expect("finds");
    check("find", &res.object().into(), &[FIND]);
}
