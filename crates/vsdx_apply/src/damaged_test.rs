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
