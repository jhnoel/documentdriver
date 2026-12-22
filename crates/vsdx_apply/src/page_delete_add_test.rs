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
