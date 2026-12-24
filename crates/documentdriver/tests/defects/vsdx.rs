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
/// of the package and of the document part, which name the lists of pages and
/// masters, are invalid_document. A page list is a note on read, and
/// unreadable_target for what asks for a page. The content types stream is a
/// note, and refuses only the operation that registers or removes a part.
#[test]
fn damaged_relationships_and_content_types() {
    const BAD: Option<&str> = Some("<Relationships");
    let png = format!("{}/x.png", temp_dir());
    let out = format!("{}/out.vsdx", temp_dir());
    let plan = |op: &str| temp_file("plan.json", format!("{{\"ops\":[{op}]}}").as_bytes());
    let set = plan(r#"{"op":"page.set","at":"page0","size":[700,800]}"#);
    let add = plan(r#"{"op":"page.add","name":"New"}"#);
    let title = plan(r#"{"op":"document.set_properties","title":"T"}"#);

    for part in ["_rels/.rels", "visio/_rels/document.xml.rels"] {
        let file = changed(&drawing(), &[(part, BAD)]);
        let want = format!("/{part} is not well-formed XML (line 1: ");
        for args in [
            &["vsdx", "read", &file][..],
            &["vsdx", "read", &file, "--page", "page0"],
            &["vsdx", "find", &file, "a"],
            &["vsdx", "xml", &file, "page0/s1"],
            &["vsdx", "render", &file, "--page", "page0", "-o", &png],
            &["vsdx", "apply", &file, &set, "-o", &out],
        ] {
            let e = fails(part, args);
            assert_eq!(e.code, "invalid_document", "{args:?}");
            assert!(e.message.starts_with(&want), "{args:?}: {}", e.message);
        }
    }

    let noted = |args: &[&str], at: &str| {
        let text = ok("noted", args);
        assert!(notes(&text).iter().any(|n| n.0 == at), "{args:?}: {text}");
    };
    let refused = |args: &[&str], path: &str| {
        let e = fails("refused", args);
        let got = (&*e.code, &*e.path);
        assert_eq!(got, ("unreadable_target", path), "{args:?}: {}", e.message);
    };
    let file = changed(&drawing(), &[("visio/pages/pages.xml", BAD)]);
    noted(&["vsdx", "read", &file], "/visio/pages/pages.xml");
    ok("title", &["vsdx", "apply", &file, &title, "-o", &out]);
    refused(&["vsdx", "read", &file, "--page", "page0"], "--page");
    refused(&["vsdx", "find", &file, "a", "--page", "page0"], "--page");
    let render = ["vsdx", "render", &file, "--page", "page0", "-o", &png];
    refused(&render, "--page");
    refused(&["vsdx", "xml", &file, "page0/s1"], "");
    refused(&["vsdx", "apply", &file, &set, "-o", &out], "ops[0]");
    refused(&["vsdx", "apply", &file, &add, "-o", &out], "ops[0]");

    // a drawing of two pages with custom properties
    let two = format!("{}/two.vsdx", temp_dir());
    let more = plan(
        r#"{"op":"page.add","name":"Two"},{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50]},{"op":"object.move","at":"page0/s1","dx":9}"#,
    );
    ok("two", &["vsdx", "apply", &drawing(), &more, "-o", &two]);
    let file = changed(&two, &[("[Content_Types].xml", BAD)]);
    let delete = plan(r#"{"op":"page.delete","at":"page1"}"#);
    let shape = plan(r#"{"op":"object.delete","at":"page0/s1"}"#);
    noted(&["vsdx", "read", &file], "[Content_Types].xml");
    ok("page", &["vsdx", "read", &file, "--page", "page0"]);
    ok("set", &["vsdx", "apply", &file, &set, "-o", &out]);
    ok("shape", &["vsdx", "apply", &file, &shape, "-o", &out]);
    refused(&["vsdx", "apply", &file, &add, "-o", &out], "ops[0]");
    refused(&["vsdx", "apply", &file, &delete, "-o", &out], "ops[0]");

    // custom properties whose tags do not match are left as they are
    let bad = "<Properties xmlns=\"http://schemas.openxmlformats.org/officeDocument/2006/custom-properties\"><a></b></Properties>";
    let file = changed(&two, &[("docProps/custom.xml", Some(bad))]);
    ok("custom", &["vsdx", "apply", &file, &shape, "-o", &out]);
}

/// A page or a page list whose XML is damaged is named in words wherever it
/// is reported: the note of a read or a search, and the error of a request
/// for the page.
#[test]
fn damaged_parts_in_words() {
    for part in ["visio/pages/page1.xml", "visio/pages/pages.xml"] {
        let file = changed(
            &drawing(),
            &[(
                part,
                Some(
                    "<PageContents xmlns=\"http://schemas.microsoft.com/office/visio/2012/main\"><b",
                ),
            )],
        );
        let want = format!("/{part} is not well-formed XML (line 1: ");
        for args in [&["vsdx", "read", &file][..], &["vsdx", "find", &file, "a"]] {
            let text = ok("noted", args);
            let found = notes(&text).iter().any(|n| n.1.contains(&want));
            assert!(found, "{args:?}: {text}");
        }
        for args in [
            &["vsdx", "read", &file, "--page", "page0"][..],
            &["vsdx", "find", &file, "a", "--page", "page0"],
            &["vsdx", "xml", &file, "page0/s1"],
        ] {
            let e = fails("asked for", args);
            assert_eq!(e.code, "unreadable_target", "{args:?}");
        }
    }
}
