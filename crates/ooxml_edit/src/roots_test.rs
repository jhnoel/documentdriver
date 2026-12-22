use crate::edit_test::*;
use crate::repair_test::{W14, root_tag};
use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

const MC_URI: &str = "http://schemas.openxmlformats.org/markup-compatibility/2006";
const REL_URI: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
const W15_URI: &str = "http://schemas.microsoft.com/office/word/2012/wordml";
const W16_URI: &str = "http://schemas.microsoft.com/office/word/2018/wordml";

const ONE: &str = "<w:p><w:r><w:t>one</w:t></w:r></w:p>";

/// open_root returns a workspace over a document whose root element is
/// `<w:document xmlns:w="..."` + attrs + `>` with body before the
/// w:sectPr, and the body's first paragraph.
fn open_root(attrs: &str, body: &str) -> (Rc<Workspace>, Node) {
    let (ws, body) = open_with(&format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<w:document xmlns:w=\"{W_URI}\"{attrs}><w:body>{body}<w:sectPr/></w:body></w:document>"
    ));
    (ws, paras(body)[0])
}

enum Step {
    Ensure(&'static str, &'static str, bool),
    Set(&'static str, &'static str),
    Unset(&'static str),
}

/// What EnsureRootNamespace added to a root and nothing uses at the end is
/// taken back to the input's bytes; what is still used, and everything the
/// input had, stays. Each row is the input root's attributes, the plan's
/// steps, and the root's start tag after the drop ("" for the input's own,
/// and then the whole part must be the input's bytes).
#[test]
fn drop_unused_root_namespaces() {
    use Step::*;
    let decl_w14 = &*format!(r#" xmlns:w14="{W14}""#);
    let decl_mc = &*format!(r#" xmlns:mc="{MC_URI}""#);
    let decl_w15 = &*format!(r#" xmlns:w15="{W15_URI}""#);
    let doc = format!(r#"<w:document xmlns:w="{W_URI}""#);
    let para_w14 = r#"<w:p w14:paraId="1"><w:r><w:t>one</w:t></w:r></w:p>"#;
    let local_mc = &*format!(
        r#"<w:p><mc:AlternateContent xmlns:mc="{MC_URI}"><mc:Fallback/></mc:AlternateContent></w:p>"#
    );
    let local_rels = &*format!(r#"<w:p xmlns:r="{REL_URI}"><w:r r:id="rId1"/></w:p>"#);
    let w14 = || Ensure("w14", W14, true);
    let rels = || Ensure("r", REL_URI, false);
    let none = String::new;
    let cases: Vec<(&str, String, Vec<Step>, String, &str)> = vec![
        (
            "w14 and a new list, unused",
            none(),
            vec![w14()],
            none(),
            ONE,
        ),
        (
            "w14 used then removed",
            none(),
            vec![w14(), Set("w14:paraId", "1"), Unset("w14:paraId")],
            none(),
            ONE,
        ),
        (
            "w14 still used",
            none(),
            vec![w14(), Set("w14:paraId", "1")],
            format!(r#"{doc}{decl_w14}{decl_mc} mc:Ignorable="w14">"#),
            ONE,
        ),
        (
            "appended to the input's list",
            format!(r#"{decl_mc}{decl_w15} mc:Ignorable="w15  w15""#),
            vec![w14()],
            none(),
            ONE,
        ),
        (
            "one of two kept",
            format!(r#"{decl_mc}{decl_w15} mc:Ignorable="w15""#),
            vec![w14(), Ensure("w16", W16_URI, true), Set("w16:x", "1")],
            format!(r#"{doc}{decl_mc}{decl_w15} mc:Ignorable="w15 w16" xmlns:w16="{W16_URI}">"#),
            ONE,
        ),
        (
            "input declares w14, unused",
            format!(r#"{decl_w14}{decl_mc} mc:Ignorable="w14""#),
            vec![w14()],
            none(),
            ONE,
        ),
        (
            "input declaration, plan's list entry",
            decl_w14.to_string(),
            vec![w14()],
            none(),
            ONE,
        ),
        (
            "mc bound to another prefix",
            format!(r#" xmlns:ve="{MC_URI}""#),
            vec![w14()],
            none(),
            ONE,
        ),
        (
            "relationships declared, unused",
            none(),
            vec![rels()],
            none(),
            ONE,
        ),
        (
            "relationships used",
            none(),
            vec![rels(), Set("r:id", "rId1")],
            format!(r#"{doc} xmlns:r="{REL_URI}">"#),
            ONE,
        ),
        (
            "used by an mc Requires list",
            none(),
            vec![
                w14(),
                Ensure("mc", MC_URI, false),
                Set("mc:Requires", "w14"),
            ],
            format!(r#"{doc}{decl_w14}{decl_mc} mc:Ignorable="w14">"#),
            ONE,
        ),
        (
            "made twice, unused",
            none(),
            vec![w14(), w14()],
            none(),
            ONE,
        ),
        (
            "input uses w14 without a list",
            decl_w14.to_string(),
            vec![w14()],
            none(),
            para_w14,
        ),
        (
            "input attribute kept on a changed element",
            decl_w14.to_string(),
            vec![w14(), Set("w:rsidR", "00A1")],
            format!("{doc}{decl_w14}>"),
            para_w14,
        ),
        (
            "input attribute changed",
            decl_w14.to_string(),
            vec![w14(), Set("w14:paraId", "2")],
            format!(r#"{doc}{decl_w14}{decl_mc} mc:Ignorable="w14">"#),
            para_w14,
        ),
        (
            "mc declared below the root",
            decl_w14.to_string(),
            vec![w14()],
            none(),
            local_mc,
        ),
        (
            "relationships declared below the root",
            none(),
            vec![rels()],
            none(),
            local_rels,
        ),
    ];
    for (name, attrs, steps, want, body) in cases {
        let (ws, p) = open_root(&attrs, body);
        let input = root_tag(&ws);
        for s in steps {
            match s {
                Ensure(prefix, uri, ign) => ws
                    .ensure_root_namespace(DOC_PART, prefix, uri, ign)
                    .unwrap(),
                Set(qname, v) => p.set_attr(qname, v).unwrap(),
                Unset(qname) => {
                    p.remove_attr(qname);
                }
            }
        }
        ws.drop_unused_root_namespaces().unwrap();
        assert_eq!(
            &root_tag(&ws),
            if want.is_empty() { &input } else { &want },
            "{name}"
        );
        if want.is_empty() {
            let doc = ws.tree(DOC_PART).unwrap();
            assert_eq!(
                doc.bytes()[..],
                *doc.original_string().as_bytes(),
                "{name}: the part is not the input's bytes"
            );
        }
    }
}

/// A declaration taken back is made again by a later EnsureRootNamespace (a
/// format's id repairs after the drop) and recorded again.
#[test]
fn drop_unused_root_namespaces_again() {
    let (ws, p) = open_root("", ONE);
    for _ in 0..2 {
        ws.ensure_root_namespace(DOC_PART, "w14", W14, true)
            .unwrap();
        ws.drop_unused_root_namespaces().unwrap();
    }
    ws.ensure_root_namespace(DOC_PART, "w14", W14, true)
        .unwrap();
    ws.repair(DOC_PART, p, "w14:paraId", "1234ABCD").unwrap();
    ws.drop_unused_root_namespaces().unwrap();
    assert_eq!(
        root_tag(&ws),
        format!(
            r#"<w:document xmlns:w="{W_URI}" xmlns:w14="{W14}" xmlns:mc="{MC_URI}" mc:Ignorable="w14">"#
        )
    );
    ws.verify().unwrap();
}
