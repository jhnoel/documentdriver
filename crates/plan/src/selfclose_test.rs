use crate::plan_test::ToyUnits;
use crate::*;
use gostd::Result;
use ooxml_tree::Node;
use std::rc::Rc;

/// The one XML part of the package self_close_pkg builds.
const PART: &str = "/x.xml";

/// Returns an in-memory package whose part /x.xml is body: ToyUnits treats
/// its spTree and spTree's element children as units.
fn self_close_pkg(body: String) -> Rc<opc::Package> {
    let types = r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?><Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    let b = opc::build_zip(&[
        opc::ZipMember {
            name: "[Content_Types].xml".into(),
            body: types.into(),
        },
        opc::ZipMember {
            name: "x.xml".into(),
            body,
        },
    ]);
    opc::open_bytes(&b.unwrap(), opc::default_limits()).unwrap()
}

/// A declared container written in the empty-element form that gets its
/// first child unit: the change of form alone is not a change of its own
/// content, but any change to its start tag in the same move is.
#[test]
fn test_container_self_closed_to_open() {
    type Edit = fn(Node) -> Result<()>;
    let cases: [(&str, &str, Edit, bool); 5] = [
        (
            "self-closed gets a child",
            r#"<spTree a="1"/>"#,
            |_| Ok(()),
            true,
        ),
        (
            "self-closed with space gets a child",
            r#"<spTree a="1" />"#,
            |_| Ok(()),
            true,
        ),
        (
            "attribute changed in the same move",
            r#"<spTree a="1"/>"#,
            |st| st.set_attr("a", "2"),
            false,
        ),
        (
            "attribute added",
            r#"<spTree a="1"/>"#,
            |st| st.set_attr("b", "1"),
            false,
        ),
        (
            "namespace declaration added",
            r#"<spTree a="1"/>"#,
            |st| st.set_attr("xmlns:q", "urn:q"),
            false,
        ),
    ];
    for (name, sp_tree, edit, ok) in cases {
        let pkg = self_close_pkg(format!(r#"<r xmlns="urn:x">{sp_tree}</r>"#));
        let root = pkg.part(PART).unwrap().tree().unwrap().root().unwrap();
        let st = root
            .elements()
            .into_iter()
            .find(|e| e.local() == "spTree")
            .unwrap();
        let ws = new_write_set();
        ws.declare_part(PART);
        ws.declare_container(PART, st);
        st.append_child(ooxml_tree::new_element("urn:x", "", "sp").unwrap())
            .unwrap();
        edit(st).unwrap();
        let r = verify(&pkg, &ws, &ToyUnits);
        assert_eq!(r.is_ok(), ok, "{name}: {r:?}");
        if let Err(e) = r {
            assert!(e.is(&err_undeclared()), "{name}: {e}");
        }
    }
}

/// The start-tag comparison of a declared container: equal when the two
/// differ only in the empty-element and open forms of the same tag, either
/// way round.
#[test]
fn test_same_tag_but_form() {
    for (name, orig, cur, want) in [
        ("identical open", r#"<X a="1">"#, r#"<X a="1">"#, true),
        ("identical empty", r#"<X a="1"/>"#, r#"<X a="1"/>"#, true),
        ("self-closed to open", r#"<X a="1"/>"#, r#"<X a="1">"#, true),
        ("open to self-closed", r#"<X a="1">"#, r#"<X a="1"/>"#, true),
        (
            "trailing space kept",
            r#"<X a="1" />"#,
            r#"<X a="1" >"#,
            true,
        ),
        (
            "trailing space lost",
            r#"<X a="1" />"#,
            r#"<X a="1">"#,
            false,
        ),
        ("attribute changed", r#"<X a="1"/>"#, r#"<X a="2">"#, false),
        (
            "attribute added",
            r#"<X a="1"/>"#,
            r#"<X a="1" b="1">"#,
            false,
        ),
        (
            "namespace declaration added",
            r#"<X a="1"/>"#,
            r#"<X a="1" xmlns:q="urn:q">"#,
            false,
        ),
        ("quote changed", r#"<X a="1"/>"#, r"<X a='1'>", false),
        ("name changed", "<X/>", "<Y>", false),
    ] {
        let open = |tag: &'static str| {
            let (start, end) = open_form(tag.as_bytes().into());
            [&start[..], &end].concat()
        };
        assert_eq!(open(orig) == open(cur), want, "{name}");
    }
}

/// What a root's declared namespaces allow and refuse, and a declared
/// repair of an attribute.
#[test]
fn test_root_namespaces_and_repairs() {
    const MC: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
    type Edit = fn(Node) -> Result<()>;
    let cases: [(&str, Edit, Option<&str>); 8] = [
        (
            "declared",
            |r| {
                r.set_attr("xmlns:n", "urn:n")
                    .and_then(|()| r.set_attr("mc:Ignorable", "a n"))
            },
            None,
        ),
        (
            "another uri",
            |r| r.set_attr("xmlns:n", "urn:m"),
            Some(r#"declares n as "urn:m", not the declared "urn:n""#),
        ),
        (
            "existing declaration",
            |r| r.set_attr("xmlns:a", "urn:z"),
            Some("changed its declaration of a"),
        ),
        (
            "undeclared prefix",
            |r| r.set_attr("xmlns:o", "urn:o"),
            Some("changed but was not targeted"),
        ),
        (
            "list entry undeclared",
            |r| r.set_attr("mc:Ignorable", "a a2"),
            Some("added a2 to its mc:Ignorable list, which no operation declared"),
        ),
        (
            "list reordered",
            |r| r.set_attr("mc:Ignorable", "n a"),
            Some("changed the existing entries of its mc:Ignorable list"),
        ),
        (
            "list lost",
            |r| {
                r.remove_attr("mc:Ignorable");
                Ok(())
            },
            Some("lost its mc:Ignorable list"),
        ),
        (
            "repaired attribute",
            |r| r.elements()[0].set_attr("id", "2"),
            None,
        ),
    ];
    for (name, edit, refused) in cases {
        let body = format!(
            r#"<r xmlns="urn:x" xmlns:mc="{MC}" xmlns:a="urn:a" mc:Ignorable="a"><p id="1"/><spTree/></r>"#
        );
        let pkg = self_close_pkg(body);
        let root = pkg.part(PART).unwrap().tree().unwrap().root().unwrap();
        let ws = new_write_set();
        ws.declare_root_namespace(PART, "n", "urn:n", true);
        ws.declare_root_namespace(PART, "a", "urn:a", false);
        ws.declare_repair(PART, root.elements()[0], "id");
        edit(root).unwrap();
        match (verify(&pkg, &ws, &ToyUnits), refused) {
            (Ok(()), None) => {}
            (Err(e), Some(why)) => {
                assert_eq!(
                    e.to_string(),
                    format!("{}: {PART}: r at byte 0 {why}", err_undeclared()),
                    "{name}"
                );
            }
            (r, _) => panic!("{name}: {r:?}"),
        }
    }
}
