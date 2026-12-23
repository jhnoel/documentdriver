//! Core properties that cannot be read, or hold a value their type does not
//! allow, and the time of the save.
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
            let (now, was) = (parts(&out).remove(PART), parts(&file).remove(PART));
            if detail.is_empty() {
                // Only the time of the save is new.
                let now = String::from_utf8(now.unwrap()).unwrap();
                let was = String::from_utf8(was.unwrap()).unwrap();
                let (kept, _) = was.split_once("</cp:coreProperties>").unwrap();
                let added = now.strip_prefix(kept).expect(&what);
                assert!(added.starts_with("<dcterms:modified "), "{what}: {now}");
            } else {
                assert_eq!(now, was, "{what}: an operation elsewhere changed the part");
            }
        }
    }
}

/// A save that changes the document sets modified to the clock's time and
/// names the part, whatever the operation; a plan that changes nothing
/// writes nothing, and a document without core properties gets none.
#[test]
fn a_save_sets_modified() {
    let (clock, later) = ("2031-02-03T04:05:06Z", "2032-01-01T00:00:00Z");
    for f in &FORMATS {
        let old = r#"<dcterms:modified xsi:type="dcterms:W3CDTF">2001-01-01T00:00:00Z</dcterms:modified>"#;
        let by = "<cp:lastModifiedBy>Bob</cp:lastModifiedBy>";
        let body = format!("{HEAD}{by}{old}</cp:coreProperties>");
        let src = changed(&f.titled(), &[(PART, Some(&body))]);
        let (other, title) = (f.plan(f.other), f.set_title("T"));
        let save = |src: &str, plan: &str, clock: &str, more: &[&str]| {
            let out = f.out();
            let args = [f.name, "apply", src, plan, "-o", &out, "--clock", clock];
            let v = ok(f.name, &[&args, more].concat());
            (out, json::parse(v.as_bytes()).unwrap())
        };
        let listed = |v: &json::Value| {
            let parts = v.get("parts").and_then(json::Value::as_array).unwrap();
            let is = |p: &json::Value| {
                p.as_str()
                    .is_some_and(|p| p.to_ascii_lowercase().ends_with(&PART.to_ascii_lowercase()))
            };
            parts.iter().any(is)
        };
        let new = body.replace("2001-01-01T00:00:00Z", clock);
        let (out, v) = save(&src, &other, clock, &[]);
        assert!(listed(&v), "{}: {v:?}", f.name);
        assert_eq!(parts(&out)[PART], new.as_bytes(), "{}", f.name);
        let changed_ids = v.get("changed").and_then(json::Value::as_array).unwrap();
        assert!(
            changed_ids.iter().all(|u| u.get("properties").is_none()),
            "{}: {v:?}",
            f.name
        );
        let (_, v) = save(&src, &other, clock, &["--dry-run"]);
        assert!(listed(&v), "{}: {v:?}", f.name);
        // The title set again to what it is changes nothing.
        let (once, _) = save(&src, &title, clock, &[]);
        let (twice, v) = save(&once, &title, later, &[]);
        assert!(!listed(&v), "{}: {v:?}", f.name);
        assert!(!std::path::Path::new(&twice).exists(), "{}", f.name);
        // No core properties: none are made.
        let rels = String::from_utf8(parts(&src).remove("_rels/.rels").unwrap()).unwrap();
        let at = rels.find("/core-properties\"").unwrap();
        let from = rels[..at].rfind("<Relationship ").unwrap();
        let to = at + rels[at..].find("/>").unwrap() + 2;
        let bare = format!("{}{}", &rels[..from], &rels[to..]);
        let none = changed(&src, &[(PART, None), ("_rels/.rels", Some(&bare))]);
        let (out, v) = save(&none, &other, clock, &[]);
        assert!(!listed(&v) && !parts(&out).contains_key(PART), "{}", f.name);
    }
}
