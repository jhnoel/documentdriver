//! What names a deleted shape or page, from refs_test.go, on the fixture
//! v20-refs.
use crate::testdrawing::{Drawing, fixture, patched};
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
