use crate::util_test::*;
use crate::*;
use ooxml_tree::Node;
use std::collections::BTreeMap;
use std::rc::Rc;

/// In a package with no /_rels/.rels, adding a relationship to the
/// package, or to a part that has none yet, fails and adds no part.
#[test]
fn add_without_package_rels() {
    let data = zip_of(&[
        (
            "[Content_Types].xml",
            r#"<?xml version="1.0" encoding="UTF-8"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/></Types>"#,
        ),
        (
            "word/document.xml",
            r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#,
        ),
    ]);
    for (source, msg) in [
        ("/", "opc: package has no /_rels/.rels"),
        (
            "/word/document.xml",
            "opc: cannot create a relationships part: package has no /_rels/.rels to model it on",
        ),
    ] {
        let p = open_mem(&data);
        let before = p.names();
        let err = p
            .rels(source)
            .unwrap()
            .add("http://example.com/t", "x.xml", false)
            .unwrap_err();
        assert!(err.is(&err_no_package_rels()));
        assert_eq!(err.to_string(), msg);
        assert_eq!(p.names(), before);
    }
}

/// The package reaches a, a reaches b and c (and itself, and an external
/// target), b reaches c and a missing part, and nothing reaches d. A
/// malformed relationships part hangs off c when broken is set.
pub(crate) fn graph(broken: bool) -> Rc<Package> {
    let rel = |id: &str, target: &str, mode: &str| {
        format!(r#"<Relationship Id="{id}" Type="urn:t" Target="{target}"{mode}/>"#)
    };
    let rels = |rs: &[String]| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships">{}</Relationships>"#,
            rs.concat()
        )
    };
    let root = rels(&[rel("r1", "x/a.xml", "")]);
    let a = rels(&[
        rel("r1", "b.xml", ""),
        rel("r2", "/x/c.xml", ""),
        rel("r3", "a.xml", ""),
        rel("r4", "http://example.com/", r#" TargetMode="External""#),
    ]);
    let b = rels(&[rel("r1", "c.xml", ""), rel("r2", "gone.xml", "")]);
    let mut ms = vec![
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/></Types>"#,
        ),
        ("_rels/.rels", &root),
        ("x/a.xml", "<a/>"),
        ("x/_rels/a.xml.rels", &a),
        ("x/b.xml", "<b/>"),
        ("x/_rels/b.xml.rels", &b),
        ("x/c.xml", "<c/>"),
        ("x/d.xml", "<d/>"),
    ];
    if broken {
        ms.push(("x/_rels/c.xml.rels", "<Relationships"));
    }
    open_mem(&zip_of(&ms))
}

fn names(m: &BTreeMap<String, String>) -> String {
    m.values().cloned().collect::<Vec<_>>().join(" ")
}

/// The parts reached from the package and from a part, a skipped part
/// neither returned nor walked, every relationship visited once with its
/// source, and an unreadable relationships part reported.
#[test]
fn reach() {
    let p = graph(false);
    let (got, ok) = p.reach("/", None, None);
    assert_eq!(
        (names(&got).as_str(), ok),
        ("/x/a.xml /x/b.xml /x/c.xml", true)
    );
    let (got, ok) = p.reach("/x/b.xml", None, None);
    assert_eq!((names(&got).as_str(), ok), ("/x/b.xml /x/c.xml", true));
    let mut seen = Vec::new();
    let (got, _) = p.reach(
        "/",
        Some(&mut |name| part_key(name) == part_key("/x/B.xml")),
        Some(&mut |src, _, target| seen.push(format!("{src}>{target}"))),
    );
    // c is still reached from a directly; b's own relationship to c is
    // not walked, so it is not visited.
    assert_eq!(names(&got), "/x/a.xml /x/c.xml");
    assert_eq!(
        seen,
        [
            "/>/x/a.xml",
            "/x/a.xml>/x/b.xml",
            "/x/a.xml>/x/c.xml",
            "/x/a.xml>/x/a.xml"
        ]
    );
    let (got, ok) = p.reach("/x/none.xml", None, None);
    assert!(ok && got.is_empty());
    assert!(
        !graph(true).reach("/", None, None).1,
        "an unreadable relationships part was not reported"
    );
}

/// A part goes with the parts it refers to that nothing else refers to, a
/// cycle with it; a part another part refers to stays, one the package does
/// not reach included; and an unreadable relationships part keeps
/// everything.
#[test]
fn only_from() {
    let only = |p: &Package, start: &str| p.only_from(&[start.to_string()]).join(" ");
    let p = graph(false);
    assert_eq!(only(&p, "/x/b.xml"), "");
    assert_eq!(only(&p, "/x/d.xml"), "/x/d.xml");
    assert_eq!(only(&p, "/x/none.xml"), "");
    p.rels("/").unwrap().remove("r1");
    assert_eq!(only(&p, "/x/a.xml"), "/x/a.xml /x/b.xml /x/c.xml");
    let d = p.rels("/x/d.xml").unwrap();
    d.add("urn:t", "c.xml", false).unwrap();
    assert_eq!(only(&p, "/x/a.xml"), "/x/a.xml /x/b.xml");
    assert_eq!(only(&graph(true), "/x/d.xml"), "");
}

/// Get answers from its id index only while the index is true.
#[test]
fn get_index() {
    let p = graph(false);
    let rels = p.rels("/x/a.xml").unwrap();
    let target = |id: &str| rels.get(id).map_or("-".to_string(), |r| r.target);
    assert_eq!([target("r2"), target("r9")], ["/x/c.xml", "-"]);
    assert!(rels.remove("r1") && !rels.remove("r1"));
    let id = rels.add("urn:t", "new.xml", false).unwrap();
    assert_eq!([target("r1"), target(&id)], ["-", "new.xml"]);
    // Edits on the tree that bypass Add and Remove, each checked while
    // the index still holds the element it changed.
    let element = |id: &str| -> Node {
        target(id); // index id's element
        rels.elements()
            .find(|e| e.attr("Id").as_deref() == Some(id))
            .unwrap()
    };
    element("r2").set_attr("Id", "r7").unwrap();
    assert_eq!([target("r2"), target("r7")], ["-", "/x/c.xml"]);
    element("r3").remove().unwrap();
    assert_eq!(target("r3"), "-");
}

/// A lookup of an id the part does not have leaves the index as it is while
/// the part is as parsed, and after the first change of each kind, made
/// through Rels or on the tree, a lookup finds what a scan finds.
#[test]
fn get_missing() {
    let second = |r: &Rels| r.elements().nth(1).unwrap();
    type Change<'a> = &'a dyn Fn(&Rels);
    let cases: [(&str, Change, &str, bool); 5] = [
        (
            "add",
            &|r| drop(r.add("urn:t", "new.xml", false).unwrap()),
            "rId1",
            true,
        ),
        (
            "rename",
            &|r| second(r).set_attr("Id", "r9").unwrap(),
            "r9",
            true,
        ),
        (
            "rename, old id",
            &|r| second(r).set_attr("Id", "r9").unwrap(),
            "r2",
            false,
        ),
        ("remove", &|r| assert!(r.remove("r2")), "r2", false),
        (
            "remove on tree",
            &|r| second(r).remove().unwrap(),
            "r2",
            false,
        ),
    ];
    for (name, change, id, want) in cases {
        let p = graph(false);
        let rels = p.rels("/x/a.xml").unwrap();
        assert!(rels.get("r9").is_none());
        let mark = second(&rels);
        if let Some(by_id) = rels.by_id.borrow_mut().as_mut() {
            by_id.insert("mark".into(), mark);
        }
        assert!(rels.get("rId1").is_none());
        let kept = |r: &Rels| r.by_id.borrow().as_ref().unwrap().contains_key("mark");
        assert!(kept(&rels), "{name}: a second missing id rebuilt the index");
        change(&rels);
        for _ in 0..2 {
            // from a new index, then from the one built
            assert_eq!(rels.get(id).is_some(), want, "{name}: {id}");
        }
    }
}

/// SetTarget changes only the Target of the relationship it names.
#[test]
fn set_target() {
    let p = graph(false);
    let rels = p.rels("/x/a.xml").unwrap();
    let pt = p.part(&rels.name()).unwrap();
    let orig = String::from_utf8(pt.original().unwrap()).unwrap();
    rels.set_target("r2", "/x/c.xml").unwrap();
    assert!(
        !p.modified().unwrap(),
        "setting the current target modified the package"
    );
    rels.set_target("r2", "#'New Name'!A1").unwrap();
    assert_eq!(rels.get("r2").unwrap().target, "#'New Name'!A1");
    let got = String::from_utf8(pt.tree().unwrap().bytes()).unwrap();
    assert_eq!(
        got,
        orig.replacen(r#"Target="/x/c.xml""#, r##"Target="#'New Name'!A1""##, 1)
    );
    assert!(p.modified().unwrap());
    rels.set_target("r2", "/x/c.xml").unwrap();
    assert!(
        !p.modified().unwrap(),
        "setting the target back left the package modified"
    );
    assert!(
        rels.set_target("r9", "x")
            .unwrap_err()
            .is(&err_no_relationship())
    );
    let none = p.rels("/x/d.xml").unwrap();
    assert!(
        none.set_target("r1", "x")
            .unwrap_err()
            .is(&err_no_relationship())
    );
    assert!(
        !p.has(&none.name()),
        "SetTarget created a relationships part"
    );
}

/// hyperlink_to finds the first external hyperlink to a target, also one
/// added, removed or changed after an earlier call.
#[test]
fn hyperlink_to() {
    const A: &str = "https://example.com/a";
    const B: &str = "https://example.com/b";
    const LINK: &str = ooxml_ctypes::REL_HYPERLINK;
    let r = graph(false).rels("/x/a.xml").unwrap();
    let add = |rel_type, target, external| r.add(rel_type, target, external).unwrap();
    assert_eq!(r.hyperlink_to(A), None);
    add(ooxml_ctypes::REL_IMAGE, A, true);
    add(LINK, A, false);
    let first = add(LINK, A, true);
    let second = add(LINK, A, true);
    assert_eq!(r.hyperlink_to(A), Some(first.clone()));
    let other = add(LINK, B, true);
    assert_eq!(r.hyperlink_to(B), Some(other));
    r.remove(&first);
    assert_eq!(r.hyperlink_to(A), Some(second.clone()));
    r.set_target(&second, B).unwrap();
    assert_eq!(r.hyperlink_to(A), None);
    assert_eq!(r.hyperlink_to(B), Some(second));
}

/// A package that declares no content type for relationships parts gets the
/// standard one for the first part it is given.
#[test]
fn add_without_a_type_for_relationships() {
    let rels =
        r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"/>"#;
    let p = open_mem(&zip_of(&[
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#,
        ),
        ("_rels/.rels", rels),
        ("x/a.xml", "<a/>"),
    ]));
    let r = p.rels("/x/a.xml").unwrap();
    r.add("urn:t", "b.xml", false).unwrap();
    assert_eq!(
        p.content_types().unwrap().lookup(&r.name()).as_deref(),
        Some(ooxml_ctypes::CT_PACKAGE_RELATIONSHIPS)
    );
}
