use crate::dangling::{NS_REL, NS_REL_STRICT};
use crate::rels_test::graph;
use crate::*;
use std::rc::Rc;

/// The relationships of /x/a.xml of the package graph gives, with content
/// body.
fn with_body(body: &str) -> Rc<Rels> {
    let p = graph(false);
    p.part("/x/a.xml")
        .unwrap()
        .set_bytes(body.as_bytes().into());
    p.rels("/x/a.xml").unwrap()
}

/// A new relationship takes no id the source names without having it,
/// whatever prefix binds the relationships namespace, Transitional or
/// Strict; an id remove took out is not passed over, and neither is one
/// another namespace's attribute holds.
#[test]
fn add_passes_over_named_ids() {
    let add = |r: &Rels| r.add("urn:t", "new.xml", false).unwrap();
    for (body, want) in [
        (
            format!(r#"<a xmlns:r="{NS_REL}"><b r:id="rId1"/><b r:id="rId3"/></a>"#),
            ["rId2", "rId4"],
        ),
        (
            format!(r#"<a><b xmlns:q="{NS_REL_STRICT}" q:embed="rId1"/><c r="rId2"/></a>"#),
            ["rId2", "rId3"],
        ),
        (
            r#"<a xmlns:r="urn:other"><b r:id="rId1"/><c r:id="rId2"/></a>"#.to_string(),
            ["rId1", "rId2"],
        ),
        (
            format!(r#"<a xmlns:r="{NS_REL}"><b r:id="rId1"/><b r:id="rId2">"#),
            ["rId1", "rId2"],
        ),
        (
            format!(
                r#"<a xmlns:r="{NS_REL}"><b r:id="rId1"/><b xmlns:r="urn:o" r:id="rId2"/></a>"#
            ),
            ["rId2", "rId3"],
        ),
    ] {
        let r = with_body(&body);
        assert_eq!([add(&r), add(&r)], want, "{body}");
    }
    let r = with_body(&format!(r#"<a xmlns:r="{NS_REL}"><b r:id="rId7"/></a>"#));
    r.removed.borrow_mut().insert("rId7".into());
    assert!(r.dangling().is_empty());
}

/// Looking up an id the relationships lack reads them once while they are
/// unmodified.
#[test]
fn get_missing() {
    let r = with_body("<a/>");
    assert!(r.get("r9").is_none());
    let any = *r.by_id.borrow().get("r2").unwrap();
    // The mark stays as long as the index is not rebuilt.
    r.by_id.borrow_mut().insert("mark".into(), any);
    assert!(r.get("r8").is_none());
    assert!(r.by_id.borrow().contains_key("mark"));
    let id = r.add("urn:t", "new.xml", false).unwrap();
    assert!(r.get(&id).is_some());
}
