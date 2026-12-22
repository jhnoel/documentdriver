use crate::edit_test::*;
use crate::*;

pub(crate) const W14: &str = "http://schemas.microsoft.com/office/word/2010/wordml";

/// start_tag returns the start tag of the document part's root.
pub(crate) fn root_tag(ws: &Workspace) -> String {
    let root = ws.tree(DOC_PART).unwrap().root().unwrap();
    String::from_utf8(root.start_tag().to_vec()).unwrap()
}

#[test]
fn repair_and_root_namespace() {
    type After<'a> = &'a dyn Fn(&Workspace); // an undeclared extra change
    let para = |ws: &Workspace| paras(ws.tree(DOC_PART).unwrap().root().unwrap().elements()[0])[0];
    let root = |ws: &Workspace| ws.tree(DOC_PART).unwrap().root().unwrap();
    let cases: [(&str, Option<After>); 5] = [
        ("declared only", None),
        (
            "another attribute of the repaired paragraph",
            Some(&|ws| para(ws).set_attr("w:rsidR", "00AB").unwrap()),
        ),
        (
            "repaired attribute removed",
            Some(&|ws| {
                para(ws).remove_attr("w14:paraId");
            }),
        ),
        (
            "another root declaration",
            Some(&|ws| root(ws).set_attr("xmlns:w15", "x").unwrap()),
        ),
        (
            "ignorable list reordered",
            Some(&|ws| root(ws).set_attr("mc:Ignorable", "w15 w14").unwrap()),
        ),
    ];
    for (name, after) in cases {
        let (ws, body) = open();
        let p = paras(body)[0];
        ws.ensure_root_namespace(DOC_PART, "w14", W14, true)
            .unwrap();
        ws.repair(DOC_PART, p, "w14:paraId", "1234ABCD").unwrap();
        let root = root_tag(&ws);
        for want in [
            &*format!(r#"xmlns:w14="{W14}""#),
            r#"xmlns:mc=""#,
            r#"mc:Ignorable="w14""#,
        ] {
            assert!(root.contains(want), "{name}: root {root} lacks {want}");
        }
        match after {
            None => ws.verify().unwrap(),
            Some(after) => {
                after(&ws);
                fails(ws.verify(), plan::err_undeclared());
            }
        }
    }
}

#[test]
fn repair_undeclared_fails() {
    let (ws, body) = open();
    paras(body)[0].set_attr("w:rsidR", "1").unwrap();
    ws.ensure_root_namespace(DOC_PART, "w14", W14, false)
        .unwrap();
    fails(ws.verify(), plan::err_undeclared());
}

#[test]
fn ensure_root_namespace_rules() {
    let (ws, _) = open();
    // The root's own namespace is never ignorable.
    ws.ensure_root_namespace(DOC_PART, "w", W_URI, true)
        .unwrap();
    assert!(
        !ws.tree(DOC_PART).unwrap().modified(),
        "declaring the root's own namespace changed the root"
    );
    let err = ws
        .ensure_root_namespace(DOC_PART, "w", "other", false)
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        format!(r#"edit: {DOC_PART}: the root binds w to "{W_URI}", not "other""#)
    );
    // Idempotent.
    for _ in 0..2 {
        ws.ensure_root_namespace(DOC_PART, "w14", W14, true)
            .unwrap();
    }
    assert_eq!(root_tag(&ws).matches("w14").count(), 2);
    ws.verify().unwrap();
}
