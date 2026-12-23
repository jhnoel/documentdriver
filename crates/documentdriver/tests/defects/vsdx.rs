//! Drawings whose page list has defects.
use crate::files::*;
use crate::testdeck_test::{temp_dir, temp_file};
use gostd::json::{self, Value};

/// A drawing without document relationships is read with no pages and a note
/// that says why; a page whose part cannot be found shows no object count,
/// never 0, and a note.
#[test]
fn defective_page_lists() {
    const DOCUMENT: &str = "visio/_rels/document.xml.rels";
    const PAGES: &str = "visio/pages/_rels/pages.xml.rels";
    for (name, body, at, want) in [
        (
            DOCUMENT,
            None,
            "/visio/_rels/document.xml.rels",
            "is not in the package",
        ),
        (
            PAGES,
            Some(""),
            "/visio/pages/pages.xml",
            "/visio/pages/_rels/pages.xml.rels is not well-formed XML",
        ),
    ] {
        let text = ok(
            name,
            &["vsdx", "read", &changed(&drawing(), &[(name, body)])],
        );
        assert!(!text.contains("vsdx:"), "{name}: {text}");
        assert!(
            notes(&text).iter().any(|n| n.0 == at && n.1.contains(want)),
            "{name}: no note at {at} says {want:?}: {text}"
        );
        let v = json::parse(text.as_bytes()).unwrap();
        for page in v.get("pages").and_then(Value::as_array).unwrap_or_default() {
            assert!(
                page.get("objects").is_none(),
                "{name}: objects of a page that was not found: {text}"
            );
        }
    }
}

/// A dashed line too long to dash is drawn solid with a note, and the ids
/// overlay draws its outline, at the page's cost.
#[test]
fn lines_far_longer_than_the_page() {
    let out = temp_file("out.vsdx", b"");
    let add = temp_file(
        "plan.json",
        br#"{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[0,200,1e18,20],"line":{"width":1,"dash":2}}]}"#,
    );
    ok("add", &["vsdx", "apply", &drawing(), &add, "-o", &out]);
    let svg = ok(
        "svg",
        &["vsdx", "read", &out, "--page", "page0", "--format", "svg"],
    );
    assert!(svg.len() < 100_000, "{} bytes", svg.len());
    let png = temp_file("out.png", b"");
    let args = ["vsdx", "render", &out, "--page", "page0", "-o", &png];
    let args = [&args[..], &["--renderer", "svg", "--overlay", "ids"]].concat();
    let done = ok("render", &args);
    let reason = "line pattern 2 drawn solid: the line is too long to dash";
    assert!(notes(&done).iter().any(|n| n.1 == reason), "{done}");
}

/// render replaces the file -o names: a link becomes the picture and the
/// file it named stays as it was, and a folder that does not exist is an io
/// error at --out.
#[cfg(unix)]
#[test]
fn render_replaces_its_output() {
    let dir = temp_dir();
    let (kept, out) = (format!("{dir}/kept.txt"), format!("{dir}/p.png"));
    std::fs::write(&kept, "kept").unwrap();
    std::os::unix::fs::symlink(&kept, &out).unwrap();
    let src = drawing();
    let args = |out| {
        let page = ["vsdx", "render", &src, "--page", "page0"];
        [&page[..], &["--renderer", "svg", "-o", out]].concat()
    };
    ok("render over a link", &args(&out));
    assert_eq!(std::fs::read(&kept).unwrap(), b"kept");
    assert!(std::fs::symlink_metadata(&out).unwrap().is_file());
    let f = fails("render into no folder", &args(&format!("{dir}/none/p.png")));
    assert_eq!((f.code.as_str(), f.path.as_str()), ("io", "--out"));
}

/// Relationships and a content types stream that are not well-formed: those
/// of the package are invalid_document; those of the document part, which
/// name the page and master lists, are a note on read and unreadable_target
/// for what asks for a page or a master; the content types stream is a note,
/// and refuses only the operation that registers a part.
#[test]
fn damaged_relationships_and_content_types() {
    const BAD: Option<&str> = Some("<Relationships");
    let png = format!("{}/x.png", temp_dir());
    let out = format!("{}/out.vsdx", temp_dir());
    let plan = |op: &str| temp_file("plan.json", format!("{{\"ops\":[{op}]}}").as_bytes());
    let set = plan(r#"{"op":"page.set","at":"page0","size":[700,800]}"#);
    let add = plan(r#"{"op":"page.add","name":"New"}"#);
    let master = plan(r#"{"op":"object.add","at":"page0","master":"master2","box":[10,10,50,50]}"#);
    let title = plan(r#"{"op":"document.set_properties","title":"T"}"#);

    let file = changed(&drawing(), &[("_rels/.rels", BAD)]);
    for args in [
        &["vsdx", "read", &file][..],
        &["vsdx", "find", &file, "a"],
        &["vsdx", "render", &file, "--page", "page0", "-o", &png],
        &["vsdx", "apply", &file, &set, "-o", &out],
    ] {
        assert_eq!(fails("package", args).code, "invalid_document", "{args:?}");
    }

    let file = changed(&drawing(), &[("visio/_rels/document.xml.rels", BAD)]);
    let noted = |args: &[&str], at: &str| {
        let text = ok("noted", args);
        assert!(notes(&text).iter().any(|n| n.0 == at), "{args:?}: {text}");
    };
    noted(&["vsdx", "read", &file], "/visio/_rels/document.xml.rels");
    noted(
        &["vsdx", "find", &file, "a"],
        "/visio/_rels/document.xml.rels",
    );
    ok("title", &["vsdx", "apply", &file, &title, "-o", &out]);
    for (args, path) in [
        (&["vsdx", "read", &file, "--page", "page0"][..], "--page"),
        (&["vsdx", "read", &file, "--master", "master2"], "--master"),
        (&["vsdx", "find", &file, "a", "--page", "page0"], "--page"),
        (
            &["vsdx", "render", &file, "--page", "page0", "-o", &png],
            "--page",
        ),
        (&["vsdx", "xml", &file, "page0/s1"], ""),
        (&["vsdx", "apply", &file, &set, "-o", &out], "ops[0]"),
        (&["vsdx", "apply", &file, &add, "-o", &out], "ops[0]"),
        (
            &["vsdx", "apply", &file, &master, "-o", &out],
            "ops[0].master",
        ),
    ] {
        let e = fails("document", args);
        assert_eq!(
            (&*e.code, &*e.path),
            ("unreadable_target", path),
            "{args:?}"
        );
    }

    let file = changed(&drawing(), &[("[Content_Types].xml", BAD)]);
    noted(&["vsdx", "read", &file], "[Content_Types].xml");
    ok("page", &["vsdx", "read", &file, "--page", "page0"]);
    ok("set", &["vsdx", "apply", &file, &set, "-o", &out]);
    let e = fails("add", &["vsdx", "apply", &file, &add, "-o", &out]);
    assert_eq!((&*e.code, &*e.path), ("unreadable_target", "ops[0]"));
}
