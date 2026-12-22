use crate::edit_test::*;

#[test]
fn parse_knows_namespaces() {
    let (ws, body) = open();
    let n = parse_at(&ws, body, "<w:r><w:t>x</w:t></w:r>");
    assert_eq!(n.space(), W_URI);
    assert_eq!(n.elements()[0].space(), W_URI);
}

#[test]
fn place_at_paragraph_content() {
    let (ws, body) = open();
    let p = paras(body)[1]; // pPr, r
    let h = ws.target(DOC_PART, "p", &[p]);
    let run = p.elements()[1];
    let n = parse_at(
        &ws,
        p,
        r#"<w:ins w:id="1" w:author="a"><w:r><w:t>new </w:t></w:r></w:ins>"#,
    );
    h.place_at(p, n, run).unwrap();
    h.place_at(p, parse_at(&ws, p, "<w:r/>"), None).unwrap();
    assert_eq!(names(p), "w:pPr w:ins w:r w:r");
    let bad = h.place_at(p, parse_at(&ws, p, "<w:r/>"), p.elements()[0]);
    assert_eq!(
        bad.unwrap_err().to_string(),
        "edit: w:r would precede w:pPr, which the schema orders before it"
    );
    assert!(
        h.place_at(p, parse_at(&ws, p, "<w:tbl/>"), None).is_err(),
        "a table placed in a paragraph"
    );
    assert!(
        ws.created(n.elements()[0]),
        "placed content not recorded as created"
    );
    ws.verify().unwrap();
    assert!(ws.declared().targets(DOC_PART) == [p]);
}

#[test]
fn replace_unit_with_another() {
    let (ws, body) = open();
    let ps = paras(body);
    let h = ws.story(DOC_PART, "body", body);
    let tbl = parse_at(&ws, body, "<w:tbl><w:tblPr/><w:tblGrid/></w:tbl>");
    h.replace_with(ps[0], tbl).unwrap();
    let p = h.replace_with_new(tbl, &w("p")).unwrap();
    assert!(body.elements()[0] == p, "replacement not in place");
    // The body already has its one sectPr: replacing the second
    // paragraph with another is refused.
    let err = h
        .replace_with(ps[1], parse_at(&ws, body, "<w:sectPr/>"))
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "edit: w:sectPr: the parent already has w:sectPr, and the schema allows one"
    );
    ws.verify().unwrap();
}
