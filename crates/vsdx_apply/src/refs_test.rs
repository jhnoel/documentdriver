//! What names a deleted shape or page, from refs_test.go, on the fixture
//! v20-refs.
use crate::testdrawing::{Drawing, fixture, members_of, patched, write};
use crate::*;
use plan::PlanResult;
use std::collections::BTreeMap;

type Parts = BTreeMap<String, String>;

/// run_on applies the plan of the operations ops to d and returns the
/// result and the written drawing.
pub(crate) fn run_on(d: Drawing, ops: &str) -> gostd::Result<(PlanResult, Drawing)> {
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
    const OP: &str = r#"{"op":"object.ungroup","at":"page0/s3"}"#;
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

/// dead_refs returns the dead_reference hazards of a result.
fn dead_refs(res: &PlanResult) -> Vec<String> {
    let dead = res.hazards.iter().filter(|h| h.kind == "dead_reference");
    dead.map(|h| {
        assert!(h.new, "{}: not new", h.at);
        format!("{}: {}", h.at, h.detail)
    })
    .collect()
}

const RENAME: &str = r#"{"op":"page.rename","at":"page1","name":"It's [2]"}"#;

/// Page.rename rewrites every formula and hyperlink that names the page,
/// wherever it is and however the name is written, and nothing else: not a
/// hyperlink to another file with a page of that name.
#[test]
fn renamed_page_is_followed() {
    const WEIGHT: &str = "<Cell N='LineWeight' V='0.01041666666666667'/>";
    const NAMING: &str =
        "<Cell N='LineWeight' V='0.01041666666666667' F='Pages[PAGE-2]!PageWidth'/>";
    let src = || patched("v20-refs", &[("visio/document.xml", WEIGHT, NAMING)]);
    let mut before = parts_of(&src());
    let (res, d) = run_on(src(), RENAME).unwrap();
    assert!(dead_refs(&res).is_empty());
    let changed: Vec<String> = res
        .changed
        .iter()
        .map(|c| String::from_utf8_lossy(&c.0).into_owned())
        .collect();
    // Page0 has only a formula rewritten, which read does not show.
    assert_eq!(changed.len(), 3);
    for (got, id) in changed.iter().zip(["page0/s2", "page1", "page2/s1"]) {
        assert!(got.starts_with(&format!("{{\"id\":\"{id}\"")), "{got}");
    }
    let quoted = "Pages[&apos;It&apos;&apos;s [2]&apos;]!";
    let mut expect = |part: &str, swaps: &[(&str, &str)]| {
        let body = before.get_mut(part).unwrap();
        for (old, new) in swaps {
            assert!(body.contains(old), "{part}: {old}");
            *body = body.replace(old, new);
        }
    };
    let pages = format!("'{quoted}PageBottomMargin");
    expect(
        "/visio/pages/pages.xml",
        &[
            ("Name='Page-2'", "Name='It&apos;s [2]'"),
            ("NameU='Page-2'", "NameU='It&apos;s [2]'"),
            ("'Pages[Page-2]!PageBottomMargin", &pages),
        ],
    );
    expect(
        "/visio/pages/page1.xml",
        &[("V='Page-2'", "V='It&apos;s [2]'")],
    );
    expect(
        "/visio/pages/page3.xml",
        &[
            ("Pages[Page-2]!", quoted),
            ("GOTOPAGE(\"Page-2\")", "GOTOPAGE(\"It&apos;s [2]\")"),
            ("V='Page-2/Sheet.4'", "V='It&apos;s [2]/Sheet.4'"),
        ],
    );
    expect("/visio/document.xml", &[("Pages[PAGE-2]!", quoted)]);
    assert!(before["/visio/pages/page3.xml"].contains("V='Page-2'"));
    for (name, body) in parts_of(&d) {
        assert_eq!(body, before[&name], "{name}");
    }
}

/// A master's formula that names the page is rewritten too.
#[test]
fn renamed_page_is_followed_in_masters() {
    let src = patched(
        "v2-master",
        &[(
            "visio/masters/master1.xml",
            "F='Width*0.5'",
            "F='Pages[Page-1]!User.k*Width*0.5'",
        )],
    );
    let (_, d) = run_on(src, r#"{"op":"page.rename","at":"page0","name":"Main"}"#).unwrap();
    let master = &parts_of(&d)["/visio/masters/master1.xml"];
    assert!(master.contains("F='Pages[Main]!User.k*Width*0.5'"));
}

/// A page renamed and renamed back leaves every reference as the input has
/// it, byte for byte.
#[test]
fn renamed_back_writes_nothing() {
    let src = patched(
        "v20-refs",
        &[(
            "visio/pages/page3.xml",
            "F='GOTOPAGE(\"Page-2\")'",
            "F='GOTOPAGE(&#34;Page-2&quot;)'",
        )],
    );
    let ops = [
        r#"{"op":"page.rename","at":"page1","name":"B"}"#,
        r#"{"op":"page.rename","at":"page1","name":"Page-2"}"#,
    ];
    let (res, _) = run_on(src, &ops.join(",")).unwrap();
    assert!(res.parts.is_empty(), "{:?}", res.parts);
}

/// What still names a deleted shape or page is reported, and only that, and
/// the cells keep their formulas.
#[test]
fn dead_references_are_reported() {
    const TO_PAGE: [&str; 3] = [
        "page0/s2: Hyperlink.Row_1.SubAddress refers to page1, which the plan deleted",
        "page2/s1: LineWeight, EventDblClick, Hyperlink.Row_1.SubAddress refer to page1, which the plan deleted",
        "page0: PageBottomMargin refers to page1, which the plan deleted",
    ];
    const RENAMED: &str = r#"{"op":"page.rename","at":"page1","name":"B"}"#;
    const REUSED: &str = r#"{"op":"page.add","name":"page-2"}"#;
    const BOX: &str = r#"{"op":"object.delete","at":"page0/s6"}"#;
    const LINK: &str = r#"{"op":"object.delete","at":"page0/s2"}"#;
    const HOLDER: &str = r#"{"op":"object.delete","at":"page2/s1"}"#;
    const NAMED: &str = r#"{"op":"object.delete","at":"page1/s4"}"#;
    for (ops, want) in [
        (
            vec![BOX],
            &[
                "page0/s1: FillForegnd refers to page0/s6, which the plan deleted",
                "page1/s4: User.w.Value refers to page0/s6, which the plan deleted",
            ][..],
        ),
        (
            vec![NAMED],
            &[
                "page2/s1: LineWeight, Hyperlink.Row_1.SubAddress refer to page1/s4, which the plan deleted",
            ],
        ),
        (vec![LINK], &[]),
        (vec![PAGE_DELETE], &TO_PAGE),
        (vec![RENAMED, PAGE_DELETE], &TO_PAGE),
        (
            vec![PAGE_DELETE, REUSED],
            &[
                "page2/s1: LineWeight, Hyperlink.Row_1.SubAddress refer to page1, which the plan deleted",
            ],
        ),
        (vec![PAGE_DELETE, LINK, HOLDER], &TO_PAGE[2..]),
    ] {
        let (res, d) = run_on(fixture("v20-refs"), &ops.join(",")).unwrap();
        assert_eq!(dead_refs(&res), want, "{ops:?}");
        if ops == [BOX] {
            assert!(parts_of(&d)["/visio/pages/page1.xml"].contains("F='Sheet.6!FillForegnd'"));
        }
    }
}

/// Page.delete refuses a page another page names as its associated page,
/// by ID.
#[test]
fn page_with_associated_page_stays() {
    let src = patched(
        "v20-refs",
        &[(
            "visio/pages/pages.xml",
            "<Page ID='2'",
            "<Page ID='2' AssociatedPage='1'",
        )],
    );
    let err = run_on(src, PAGE_DELETE)
        .map(|_| ())
        .unwrap_err()
        .to_string();
    let want = "page1 is the associated page of page2; delete page2 first";
    assert!(err.contains(want), "{err}");
}

/// A plan of many renames writes what a plan for each of them writes: page
/// names that change hands, that only a dangling reference had, that hold a
/// "/" or a quote, and renames between other operations.
#[test]
fn many_renames_are_renames_in_turn() {
    const PAGE: &str = "<Cell N='FlipY' V='0'/><ForeignData";
    const NAMING: &str = "<Cell N='FlipY' V='0'/><Cell N='LineWeight' V='0' \
        F='Pages[B]!A+Pages[third]!A+Pages[Page 3]!A+Pages[C/D]!A\
        +HYPERLINK(\"\",\"c/d/Sheet.1\")'/><ForeignData";
    const NAMES: [&str; 2] = [
        "Name='Page 3' NameU='Page 3'",
        "Name='Page 3' NameU='Third'",
    ];
    let src = || {
        patched(
            "v20-refs",
            &[
                ("visio/pages/pages.xml", NAMES[0], NAMES[1]),
                ("visio/pages/page3.xml", PAGE, NAMING),
            ],
        )
    };
    let rename =
        |(page, name)| format!(r#"{{"op":"page.rename","at":"page{page}","name":"{name}"}}"#);
    let mut plans: Vec<Vec<String>> = [
        &[(1, "T"), (2, "Page-2"), (1, "Page 3"), (2, "Z"), (1, "Y")][..],
        &[(0, "B"), (0, "Q"), (2, "b"), (2, "W")],
        &[
            (1, "C"),
            (0, "C/D"),
            (1, "E"),
            (0, "it's [1]/x"),
            (0, "C"),
            (0, "last"),
        ],
        &[(2, "third"), (2, "THIRD"), (2, "Page 3"), (2, "V")],
        &[(1, "M"), (1, "N"), (1, "O")],
    ]
    .iter()
    .map(|plan| plan.iter().copied().map(rename).collect())
    .collect();
    let mixed = plans.last_mut().unwrap();
    mixed.insert(2, r#"{"op":"object.delete","at":"page2/s1"}"#.into());
    mixed.insert(1, r#"{"op":"object.duplicate","at":"page0/s2"}"#.into());
    for plan in plans {
        let (_, once) = run_on(src(), &plan.join(",")).unwrap();
        let turns = plan.iter().fold(src(), |d, op| run_on(d, op).unwrap().1);
        assert_eq!(parts_of(&once), parts_of(&turns), "{plan:?}");
    }
}
