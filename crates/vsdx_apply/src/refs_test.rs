//! What names a deleted shape or page, from refs_test.go, on the fixture
//! v20-refs.
use crate::testdrawing::{Drawing, fixture, members_of, patched, write};
use crate::*;
use plan::PlanResult;
use std::collections::BTreeMap;

type Parts = BTreeMap<String, String>;

/// run_on applies the plan of the operations ops to d and returns the
/// result and the written drawing.
fn run_on(d: Drawing, ops: &str) -> gostd::Result<(PlanResult, Drawing)> {
    let out = d.dir.file("out.vsdx");
    let opt = Options {
        out: out.clone(),
        ..Default::default()
    };
    let (plan, errs) = vsdx_ops::parse_plan(format!("{{\"ops\":[{ops}]}}").as_bytes());
    assert!(errs.is_empty(), "{errs:?}");
    let res = run(&d.path, plan.as_ref(), &opt)?;
    Ok((
        res,
        Drawing {
            dir: d.dir,
            path: out,
        },
    ))
}

/// parts_of returns the parts of d as text.
fn parts_of(d: &Drawing) -> Parts {
    let parts = laws::parts(&d.path).unwrap();
    let text = |b: Vec<u8>| String::from_utf8_lossy(&b).into_owned();
    parts.into_iter().map(|(n, b)| (n, text(b))).collect()
}

/// Object.delete removes the comment, the data link, the validation issue
/// and the RefBy of the deleted shape and nothing else those parts hold.
#[test]
fn deleted_shape_takes_its_comment() {
    let before = parts_of(&fixture("v20-refs"));
    let (res, d) = run_on(
        fixture("v20-refs"),
        r#"{"op":"object.delete","at":"page0/s6"}"#,
    )
    .unwrap();
    assert_eq!(res.deleted, ["page0/s6"]);
    let mut after = parts_of(&d);
    let gone = |after: &mut Parts, part: &str, element: &str| {
        let was = &before[part];
        assert_eq!(was.matches(element).count(), 1, "{part}: {element}");
        assert_eq!(after.remove(part).unwrap(), was.replace(element, ""));
    };
    gone(
        &mut after,
        "/visio/comments.xml",
        "<CommentEntry AuthorID='1' PageID='0' ShapeID='6' Date='2026-01-01T00:00:00' CommentID='1'>about box 6</CommentEntry>",
    );
    gone(
        &mut after,
        "/visio/data/recordsets.xml",
        "<RowMap RowID='1' PageID='0' ShapeID='6'/>",
    );
    gone(
        &mut after,
        "/visio/validation.xml",
        "<Issue ID='1'><IssueTarget PageID='0' ShapeID='6'/><RuleInfo RuleSetID='1' RuleID='1'/></Issue>",
    );
    let pages = after.remove("/visio/pages/pages.xml").unwrap();
    assert!(!pages.contains("RefBy") && pages.contains("<Trigger N='RecalcColor'"));
    after.remove("/visio/pages/page1.xml");
    for (name, body) in after {
        assert_eq!(body, before[&name], "{name}");
    }
}

/// A new shape never takes an ID something outside its page still names: a
/// formula and a hyperlink of another page (page1/s4, deleted by an earlier
/// plan), or a comment.
#[test]
fn new_shape_takes_no_named_id() {
    let (_, deleted) = run_on(
        fixture("v20-refs"),
        r#"{"op":"object.delete","at":"page1/s4"}"#,
    )
    .unwrap();
    let again = Drawing {
        path: deleted.dir.file("in.vsdx"),
        dir: deleted.dir,
    };
    std::fs::rename(&deleted.path, &again.path).unwrap();
    let commented = patched(
        "v20-refs",
        &[("visio/comments.xml", "ShapeID='4'", "ShapeID='9'")],
    );
    for (d, want) in [(again, "page1/s5"), (commented, "page1/s10")] {
        let (res, _) = run_on(
            d,
            r#"{"op":"object.add","at":"page1","geom":"rect","box":[10,10,50,50],"as":"n"}"#,
        )
        .unwrap();
        assert_eq!(res.aliases["n"], want);
    }
}

/// A new page does not take the ID of a page that is gone but that a
/// comment still names.
#[test]
fn new_page_takes_no_named_id() {
    let d = patched(
        "v20-refs",
        &[("visio/comments.xml", "PageID='1'", "PageID='7'")],
    );
    let (res, _) = run_on(d, r#"{"op":"page.add","name":"New","as":"n"}"#).unwrap();
    assert_eq!(res.aliases["n"], "page8");
}

/// Group.ungroup refuses a group that has a comment and takes one without.
#[test]
fn ungroup_keeps_the_comment() {
    const OP: &str = r#"{"op":"group.ungroup","at":"page0/s3"}"#;
    let err = run_on(fixture("v20-refs"), OP).err().unwrap();
    assert!(err.to_string().contains("page0/s3 has a comment"), "{err}");
    let d = patched(
        "v20-refs",
        &[("visio/comments.xml", "PageID='0' ShapeID='3'", "PageID='0'")],
    );
    run_on(d, OP).unwrap();
}

/// A comments part that is not well formed, a defect the drawing already
/// has, blocks no deletion and stays as it is.
#[test]
fn delete_with_broken_comments() {
    let broken = || patched("v20-refs", &[("visio/comments.xml", "</CommentList>", "")]);
    let (_, d) = run_on(broken(), r#"{"op":"object.delete","at":"page0/s6"}"#).unwrap();
    assert_eq!(
        parts_of(&d)["/visio/comments.xml"],
        parts_of(&broken())["/visio/comments.xml"]
    );
}

/// in_package checks that d has the parts of want and none of gone.
fn in_package(d: &Drawing, want: &[&str], gone: &[&str]) {
    let parts = parts_of(d);
    for name in want {
        assert!(parts.contains_key(*name), "{name} went");
    }
    for name in gone {
        assert!(!parts.contains_key(*name), "{name} is still in the file");
    }
}

const PICTURE: &str = "/visio/media/image1.png";
const OBJECT: &str = "/visio/embeddings/oleObject1.bin";
const PAGE_DELETE: &str = r#"{"op":"page.delete","at":"page1"}"#;

/// Page.delete takes the page's picture, embedded document and
/// relationships with it, and what names the page by ID, and a part
/// something else uses stays: a picture of another page, or one a part the
/// package does not reach refers to.
#[test]
fn deleted_page_releases_its_parts() {
    let (_, d) = run_on(fixture("v20-refs"), PAGE_DELETE).unwrap();
    in_package(
        &d,
        &["/visio/media/image2.png"],
        &[
            PICTURE,
            OBJECT,
            "/visio/pages/page2.xml",
            "/visio/pages/_rels/page2.xml.rels",
        ],
    );
    let parts = parts_of(&d);
    for (part, want, gone) in [
        ("/visio/comments.xml", "about box 6", "on page 2"),
        ("/visio/data/recordsets.xml", "RowID='1'", "RowID='2'"),
        ("/visio/validation.xml", "Issue ID='1'", "Issue ID='2'"),
        ("/visio/windows.xml", "Page='0'", "Page='1'"),
        (
            "/visio/document.xml",
            "<PublishedPage ID='0'/>",
            "<PublishedPage ID='1'/>",
        ),
    ] {
        let body = &parts[part];
        assert!(body.contains(want) && !body.contains(gone), "{body}");
    }
    let shared = patched(
        "v20-refs",
        &[(
            "visio/pages/_rels/page3.xml.rels",
            "image2.png",
            "image1.png",
        )],
    );
    let (_, d) = run_on(shared, PAGE_DELETE).unwrap();
    in_package(&d, &[PICTURE], &[OBJECT]);

    let mut members = members_of("v20-refs");
    members.insert("visio/stray.xml".into(), b"<stray/>".to_vec());
    members.insert(
        "visio/_rels/stray.xml.rels".into(),
        br#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="urn:t" Target="media/image1.png"/></Relationships>"#.to_vec(),
    );
    let (_, d) = run_on(write(&members), PAGE_DELETE).unwrap();
    in_package(&d, &[PICTURE], &[OBJECT]);
}

/// No picture goes when a relationships part cannot be read: it may name
/// the picture.
#[test]
fn page_delete_keeps_parts_it_cannot_judge() {
    let broken = patched(
        "v20-refs",
        &[("visio/pages/_rels/page3.xml.rels", "</Relationships>", "")],
    );
    let (_, d) = run_on(broken, PAGE_DELETE).unwrap();
    in_package(&d, &[PICTURE, OBJECT], &["/visio/pages/page2.xml"]);
}

/// Object.delete takes an embedded document with it, and a relationship
/// another shape of the page uses stays.
#[test]
fn deleted_object_releases_its_document() {
    const OP: &str = r#"{"op":"object.delete","at":"page1/s2"}"#;
    let (_, d) = run_on(fixture("v20-refs"), OP).unwrap();
    in_package(&d, &[PICTURE], &[OBJECT]);
    let shared = patched(
        "v20-refs",
        &[("visio/pages/page2.xml", "r:id='rId1'", "r:id='rId2'")],
    );
    let (_, d) = run_on(shared, OP).unwrap();
    in_package(&d, &[OBJECT], &[]);
}
