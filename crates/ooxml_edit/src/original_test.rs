use crate::edit_test::*;

/// Original gives an element's input form, whatever the plan has changed
/// in it since, resolving the prefixes declared above it; an element the
/// plan made has none.
#[test]
fn original() {
    let (ws, body) = open();
    let p = paras(body)[1];
    let h = ws.target(DOC_PART, "p2", &[p]);
    h.set_attr(&path(&["pPr", "jc"]), "w:val", "center")
        .unwrap();
    h.ensure(&path(&["pPr"]), &w("keepNext")).unwrap();
    let o = h.original_branch(0).unwrap().unwrap();
    let want = r#"<w:p><w:pPr><w:jc w:val="left"/></w:pPr><w:r><w:t>two</w:t></w:r></w:p>"#;
    assert_eq!(o.raw_string(), want);
    assert!(
        W_NS.is(o, "p") && o.parent().is_none(),
        "original is not a detached w:p"
    );
    assert_ne!(xml(p), want, "the live element was not changed");
    let again = || h.original_branch(0).unwrap().unwrap();
    assert!(again() == o, "a second copy was made");
    o.set_attr("x", "1").unwrap();
    assert_eq!(again().raw_string(), want, "a changed copy was given");
    let made = h.find(&path(&["pPr", "keepNext"])).unwrap();
    assert_eq!(ws.original(DOC_PART, made).unwrap(), None);
}
