//! Plans that delete a page and add pages.
use crate::testdrawing::fixture;
use crate::*;

/// run_page_plan applies the plan text to the fixture v8-pages (page0 in
/// page1.xml, page1 in page2.xml, page3 in page3.xml) and returns what it
/// deleted, the names of the written drawing's pages and its page parts.
fn run_page_plan(text: &str) -> (Vec<String>, Vec<String>, Vec<String>) {
    let d = fixture("v8-pages");
    let out = d.dir.file("out.vsdx");
    let opt = Options {
        out: out.clone(),
        ..Default::default()
    };
    let (plan, errs) = vsdx_ops::parse_plan(text.as_bytes());
    assert!(errs.is_empty(), "{errs:?}");
    let res = run(&d.path, plan.as_ref(), &opt).unwrap();
    let written = std::fs::read(&out).unwrap();
    let names = vsdx_read::document(&written, "")
        .unwrap()
        .pages
        .iter()
        .map(|p| p.name.clone())
        .collect();
    let mut parts: Vec<String> = opc::open(&out)
        .unwrap()
        .names()
        .into_iter()
        .filter(|n| n.starts_with("/visio/pages/page") && !n.ends_with("pages.xml"))
        .collect();
    parts.sort();
    (res.deleted, names, parts)
}

/// page_parts are the part names of the pages numbered ns.
fn page_parts(ns: &[usize]) -> Vec<String> {
    ns.iter()
        .map(|n| format!("/visio/pages/page{n}.xml"))
        .collect()
}

/// Each page added after a deletion has a part of its own, never the
/// deleted page's part name.
#[test]
fn page_delete_then_add() {
    let (deleted, names, parts) = run_page_plan(
        r#"{"ops":[
 {"op":"page.delete","at":"page1"},
 {"op":"page.add","name":"One","as":"a"},
 {"op":"object.add","at":"$a","geom":"rect","box":[10,10,50,50]},
 {"op":"page.add","name":"Two"}]}"#,
    );
    assert_eq!(deleted, ["page1"]);
    assert_eq!(names.len(), 4);
    assert!(
        ["One", "Two"].iter().all(|n| names.iter().any(|m| m == n)),
        "{names:?}"
    );
    assert_eq!(parts, page_parts(&[1, 3, 4, 5]));
}

/// The part name of a page the plan itself made and deleted is free again.
#[test]
fn page_made_deleted_then_add() {
    let (_, _, parts) = run_page_plan(
        r#"{"ops":[
 {"op":"page.add","name":"One","as":"a"},
 {"op":"page.delete","at":"$a"},
 {"op":"page.add","name":"Two"}]}"#,
    );
    assert_eq!(parts, page_parts(&[1, 2, 3, 4]));
}

/// `to` with `position` says where a new page goes, and `at`, a page that
/// is not there and one of the two alone are refused where they stand.
#[test]
fn page_add_to() {
    let add = |rest: &str| format!(r#"{{"ops":[{{"op":"page.add","name":"New"{rest}}}]}}"#);
    let (_, before, _) = run_page_plan(r#"{"ops":[{"op":"page.rename","at":"page1","name":"B"}]}"#);
    for (position, step) in [("before", 0), ("after", 1)] {
        for (i, page) in ["page0", "page1"].into_iter().enumerate() {
            let plan = add(&format!(r#","to":"{page}","position":"{position}""#));
            let (_, names, _) = run_page_plan(&plan);
            assert_eq!(names.len(), before.len() + 1);
            assert_eq!(names[i + step], "New", "{plan}: {names:?}");
        }
    }
    for (rest, want) in [
        (
            r#","at":"page0","position":"after""#,
            r#"ops[0].at: unknown field "at""#,
        ),
        (r#","to":"page0""#, "to and position go together"),
        (r#","position":"after""#, "to and position go together"),
        (
            r#","to":"page9","position":"after""#,
            "ops[0].to: no page9: not found",
        ),
        (
            r#","to":"page0/s1","position":"after""#,
            "ops[0].to: to must be a page address or $name",
        ),
    ] {
        let (plan, errs) = vsdx_ops::parse_plan(add(rest).as_bytes());
        let got = if errs.is_empty() {
            let d = fixture("v8-pages");
            let opt = Options {
                out: d.dir.file("out.vsdx"),
                ..Default::default()
            };
            run(&d.path, plan.as_ref(), &opt).unwrap_err().to_string()
        } else {
            errs.to_string()
        };
        assert!(got.contains(want), "{rest}: {got}");
    }
}
