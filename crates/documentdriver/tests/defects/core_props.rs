//! Core properties that cannot be read, or hold a value their type does not
//! allow.
use crate::files::*;
use gostd::json;

const PART: &str = "docProps/core.xml";
/// HEAD starts a core properties part, on two lines.
const HEAD: &str = concat!(
    r#"<?xml version="1.0"?>"#,
    "\n",
    r#"<cp:coreProperties xmlns:cp="http://schemas.openxmlformats.org/package/2006/metadata/core-properties" xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:dcterms="http://purl.org/dc/terms/" xmlns:xsi="http://www.w3.org/2001/XMLSchema-instance">"#,
    "\n",
);
/// BAD_DATE is a created property whose value is no date.
const BAD_DATE: &str = r#"<dcterms:created xsi:type="dcterms:W3CDTF">not a date</dcterms:created>"#;

/// Core properties that cannot be read are left out of read with one note
/// that says why, document.set_properties is unreadable_target saying it,
/// and an operation elsewhere applies and leaves the part's bytes alone. A
/// value that is no date is shown and kept as it is stored.
#[test]
fn malformed_core_props() {
    let entity = format!("{HEAD}<dc:title>&bad;</dc:title></cp:coreProperties>");
    let date = format!("{HEAD}<dc:title>old</dc:title>{BAD_DATE}</cp:coreProperties>");
    let cases = [
        (
            "not well formed",
            Some(entity.as_str()),
            PART,
            "docProps/core.xml is not well-formed XML (line 3: invalid or undefined reference)",
        ),
        (
            "another root",
            Some(r#"<Properties xmlns="x"/>"#),
            PART,
            "docProps/core.xml has no cp:coreProperties root (its root is <Properties>)",
        ),
        (
            "missing",
            None,
            "_rels/.rels",
            "the package relationship to the core properties names docProps/core.xml, which is not in the package",
        ),
        ("bad date", Some(date.as_str()), "", ""),
    ];
    for f in &FORMATS {
        let (src, title, other) = (f.titled(), f.set_title("T"), f.plan(f.other));
        for (name, body, at, detail) in cases {
            let what = format!("{}: {name}", f.name);
            let file = changed(&src, &[(PART, body)]);
            let read = ok(&what, &[f.name, "read", &file]);
            assert!(
                read.contains(f.shows),
                "{what}: read does not show {}: {read}",
                f.shows
            );
            let mut got = notes(&read);
            got.iter_mut()
                .for_each(|n| n.0 = n.0.trim_start_matches('/').into());
            got.retain(|n| n.0 == PART || n.0 == "_rels/.rels");
            let out = f.out();
            let args = [f.name, "apply", &file, &title, "-o", &out];
            if detail.is_empty() {
                let v = json::parse(read.as_bytes()).unwrap();
                let created = v.get("properties").map(|p| field(p, "created"));
                assert!(
                    got.is_empty() && created.as_deref() == Some("not a date"),
                    "{what}: {created:?} {got:?}"
                );
                ok(&what, &args);
                let now = String::from_utf8(parts(&out).remove(PART).unwrap()).unwrap();
                assert!(
                    now.contains(&format!("<dc:title>T</dc:title>{BAD_DATE}")),
                    "{what}: {now}"
                );
            } else {
                let want = (
                    at.to_string(),
                    format!("the document's properties cannot be read and are left out: {detail}"),
                );
                assert_eq!(got, [want], "{what}");
                let e = fails(&what, &args);
                assert_eq!(
                    (e.code.as_str(), e.path.as_str(), e.detail.as_str()),
                    ("unreadable_target", "ops[0]", detail),
                    "{what}"
                );
                assert_eq!(
                    e.message,
                    "the document's properties cannot be read, so document.set_properties cannot set them",
                    "{what}"
                );
            }
            let out = f.out();
            ok(&what, &[f.name, "apply", &file, &other, "-o", &out]);
            assert_eq!(
                parts(&out).get(PART),
                parts(&file).get(PART),
                "{what}: an operation elsewhere changed the part"
            );
        }
    }
}
