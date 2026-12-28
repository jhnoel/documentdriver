//! Plans on drawings with a damaged part: the error has the contract's
//! code, and damage a plan does not touch does not stop it.
use crate::testdrawing::{Members, fixture, members_of, patched, write};
use crate::*;

/// One plan for each way an operation reaches the parts of v20-refs.
const PLANS: &[&str] = &[
    r#"{"op":"text.set","at":"page0/s1","html":"<p>x</p>"}"#,
    r#"{"op":"object.set","at":"page0/s1","fill":"123456","hyperlinks":[{"address":"https://a.example"}]}"#,
    r#"{"op":"object.add","at":"page0","geom":"rect","box":[10,10,50,50]}"#,
    r#"{"op":"object.move","at":"page0/s1","dx":5}"#,
    r#"{"op":"object.duplicate","at":"page1/s1","dx":5}"#,
    r#"{"op":"object.delete","at":"page0/s6"}"#,
    r#"{"op":"object.delete","at":"page1/s1"}"#,
    r#"{"op":"object.group","at":["page0/s1","page0/s2"]}"#,
    r#"{"op":"page.add","name":"New"}"#,
    r#"{"op":"page.rename","at":"page1","name":"New"}"#,
    r#"{"op":"page.set","at":"page0","size":[700,800]}"#,
    r#"{"op":"page.delete","at":"page1"}"#,
    r#"{"op":"document.set_properties","title":"T"}"#,
];

/// The codes and paths of the errors plan op gives on the drawing at path.
fn codes(path: &str, op: &str) -> Vec<(String, String)> {
    let (plan, errs) = vsdx_ops::parse_plan(format!("{{\"ops\":[{op}]}}").as_bytes());
    assert!(errs.is_empty(), "{op}: {errs}");
    let opt = Options {
        dry_run: true,
        ..Default::default()
    };
    match run(path, plan.as_ref(), &opt) {
        Ok(_) => Vec::new(),
        Err(err) => cli::as_errors(&err)
            .iter()
            .map(|e| (e.code.to_string(), e.path.clone()))
            .collect(),
    }
}

/// Each XML member of v20-refs damaged near its end, at its start, and cut,
/// under each plan: never internal, and invalid_document when read cannot
/// open the drawing either.
#[test]
fn every_part_damaged() {
    let whole: Members = members_of("v20-refs");
    let xml = |n: &&String| n.ends_with(".xml") || n.ends_with(".rels");
    for name in whole.keys().filter(xml) {
        let body = String::from_utf8(whole[name].to_vec()).unwrap();
        let end = body.rfind("</").unwrap_or(body.len());
        for (how, bad) in [
            ("end", format!("{}<x a=1/>{}", &body[..end], &body[end..])),
            ("start", format!("<{body}")),
            ("cut", body[..end].to_string()),
        ] {
            let mut members = whole.clone();
            members.insert(name.clone(), bad.into_bytes());
            let d = write(&members);
            let data = std::fs::read(&d.path).unwrap();
            let opens = vsdx_read::document(&data, "sha256:x").is_ok();
            for op in PLANS {
                for (code, path) in codes(&d.path, op) {
                    let at = format!("{name}, {how}: {op}: {code} at {path:?}");
                    assert_ne!(code, cli::CODE_INTERNAL, "{at}");
                    assert_eq!(code == cli::CODE_INVALID_DOCUMENT, !opens, "{at}");
                }
            }
        }
    }
}

/// An operation that must change a damaged part is refused as one on an
/// unreadable target; a page.rename leaves a damaged page as it is.
#[test]
fn damaged_parts_of_an_operation() {
    let mut members = members_of("v20-refs");
    let types = members.get_mut("[Content_Types].xml").unwrap();
    types.extend_from_slice(b"<");
    let refused = vec![(
        cli::CODE_UNREADABLE_TARGET.to_string(),
        "ops[0]".to_string(),
    )];
    let d = write(&members);
    let picture = r#"{"op":"object.delete","at":"page1/s1"}"#;
    assert!(codes(&fixture("v20-refs").path, picture).is_empty());
    assert_eq!(codes(&d.path, picture), refused);

    let end = "</PageContents>";
    let broken = format!("<x a=1/>{end}");
    let d = patched("v20-refs", &[("visio/pages/page1.xml", end, &broken)]);
    let rename = r#"{"op":"page.rename","at":"page1","name":"New"}"#;
    assert_eq!(codes(&d.path, rename), []);
}

/// A validation issue with several targets, and an issue inside another, go
/// once with the shape they name.
#[test]
fn issues_with_several_targets() {
    let target = "<IssueTarget PageID='0' ShapeID='6'/>";
    let inner = format!("{target}<Issue ID='9'>{target}</Issue>{target}");
    let d = patched("v20-refs", &[("visio/validation.xml", target, &inner)]);
    assert_eq!(codes(&d.path, PLANS[5]), []);
}

/// Nested ID-ref elements inside a removed issue or comment (whether directly
/// inside an IssueTarget or wrapped in a foreign namespace) go once with their
/// enclosing element and never fail with edit's outside-handle error.
#[test]
fn issues_with_nested_or_foreign_targets() {
    let target = "<IssueTarget PageID='0' ShapeID='6'/>";
    let ns = vsdx_vsd::NS_MAIN2012;
    let cases = [
        // Foreign-namespace wrapper after IssueTarget inside the same Issue.
        (
            "visio/validation.xml",
            target,
            format!(
                "{target}<x xmlns='urn:other'><IssueTarget xmlns='{ns}' PageID='0' ShapeID='6'/></x>"
            ),
            PLANS[5],
        ),
        // Nested IssueTarget directly inside IssueTarget under Issue.
        (
            "visio/validation.xml",
            target,
            format!("<IssueTarget PageID='0' ShapeID='6'>{target}</IssueTarget>"),
            PLANS[5],
        ),
        // Nested Issue inside IssueTarget under Issue.
        (
            "visio/validation.xml",
            target,
            format!(
                "<IssueTarget PageID='0' ShapeID='6'><Issue ID='9'>{target}</Issue></IssueTarget>"
            ),
            PLANS[5],
        ),
        // Window inside IssueTarget under Issue.
        (
            "visio/validation.xml",
            target,
            "<IssueTarget PageID='0' ShapeID='6'><Window Page='0' Sheet='6'/></IssueTarget>"
                .to_string(),
            PLANS[5],
        ),
        // Foreign-namespace wrapper inside a removed CommentEntry.
        (
            "visio/comments.xml",
            "about box 6",
            format!(
                "<x xmlns='urn:other'><CommentEntry xmlns='{ns}' AuthorID='1' PageID='0' ShapeID='6' Date='2026-01-01T00:00:00' CommentID='9'>nested</CommentEntry></x>"
            ),
            PLANS[5],
        ),
        // Same nested IssueTarget shape on page.delete (page1 -> Issue ID='2').
        (
            "visio/validation.xml",
            "<IssueTarget PageID='1' ShapeID='4294967295'/>",
            "<IssueTarget PageID='1' ShapeID='4294967295'><IssueTarget PageID='1' ShapeID='4294967295'/></IssueTarget>"
                .to_string(),
            PLANS[11],
        ),
    ];
    for (part, old, new, plan) in cases {
        let d = patched("v20-refs", &[(part, old, &new)]);
        assert_eq!(codes(&d.path, plan), [], "{part}: {new}");
    }
}

/// A drawing whose style sheets do not include 3, Visio's Normal, takes new
/// shapes, connectors and groups: they name a style sheet it has, or none.
#[test]
fn drawings_without_the_normal_style() {
    for zero in ["ID='0'", "ID='40'"] {
        let mut members = members_of("v20-refs");
        for (name, body) in &mut members {
            if name.ends_with(".xml") {
                let text = String::from_utf8(body.clone()).unwrap();
                *body = text
                    .replace("Style='3'", "Style='33'")
                    .replace("<StyleSheet ID='3'", "<StyleSheet ID='33'")
                    .replace("<StyleSheet ID='0'", &format!("<StyleSheet {zero}"))
                    .into_bytes();
            }
        }
        let d = write(&members);
        for op in [
            r#"{"op":"object.add","at":"page0","geom":"rect","box":[1,1,50,50]}"#,
            r#"{"op":"object.add","at":"page0","kind":"connector","from":[1,1],"to":[50,50]}"#,
            r#"{"op":"object.group","at":["page0/s1","page0/s2"]}"#,
        ] {
            assert_eq!(codes(&d.path, op), [], "{zero} {op}");
        }
    }
}

/// A drawing without style sheets takes a new shape, connector and group,
/// which name none.
#[test]
fn drawings_without_style_sheets() {
    let mut members = members_of("v20-refs");
    for (name, body) in &mut members {
        if name.ends_with(".xml") {
            let mut text = String::from_utf8(body.clone()).unwrap();
            if let (Some(from), Some(to)) = (text.find("<StyleSheets"), text.find("</StyleSheets>"))
            {
                text.replace_range(from..to + "</StyleSheets>".len(), "");
            }
            for name in ["LineStyle", "FillStyle", "TextStyle"] {
                for id in ["0", "1", "2", "3"] {
                    text = text.replace(&format!(" {name}='{id}'"), "");
                }
            }
            *body = text.into_bytes();
        }
    }
    let d = write(&members);
    for op in [
        r#"{"op":"object.add","at":"page0","geom":"rect","box":[1,1,50,50],"html":"<p>A</p>"}"#,
        r#"{"op":"object.add","at":"page0","kind":"connector","from":[1,1],"to":[50,50]}"#,
        r#"{"op":"page.add","name":"Two"}"#,
    ] {
        assert_eq!(codes(&d.path, op), [], "{op}");
    }
}

/// A shape whose place cannot be read is refused with the cell that is
/// missing or wrong.
#[test]
fn a_shape_without_a_transform_names_the_cell() {
    let shape = |cells: &str| {
        let end = "</Shapes>";
        let cells = format!(
            "<Shape ID='90' Type='Shape'><Cell N='PinX' V='1'/><Cell N='PinY' V='1'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/>{cells}</Shape>{end}"
        );
        patched("v5-glue", &[("visio/pages/page1.xml", end, &cells)])
    };
    for (cells, want) in [
        ("", "its cell Angle is not stored"),
        ("<Cell N='Angle' V='x'/>", "its cell Angle is not a number"),
        (
            "<Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/>",
            "its cell FlipY is not stored",
        ),
    ] {
        let d = shape(cells);
        for op in [
            r#"{"op":"object.move","at":"page0/s90","dx":1,"dy":1}"#,
            r#"{"op":"object.set","at":"page0/s90","box":[1,1,50,50]}"#,
            r#"{"op":"object.add","at":"page0","kind":"connector","from_glue":"s90","to":[50,50]}"#,
        ] {
            let (plan, errs) = vsdx_ops::parse_plan(format!(r#"{{"ops":[{op}]}}"#).as_bytes());
            assert!(errs.is_empty(), "{op}: {errs}");
            let opt = Options {
                dry_run: true,
                ..Default::default()
            };
            let err = run(&d.path, plan.as_ref(), &opt).err().unwrap();
            assert!(err.to_string().ends_with(want), "{op}: {err}");
        }
    }
}
