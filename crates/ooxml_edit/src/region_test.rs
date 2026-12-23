use crate::edit_test::*;
use crate::*;

#[test]
fn range_joins_paragraphs() {
    let (ws, body) = open();
    let ps = paras(body);
    let h = ws.range(DOC_PART, "ps", ps[0], ps[1]).unwrap();
    // Join: the first paragraph's run moves to the front of the second's
    // content, and the first paragraph goes.
    let run = ps[0].elements()[0];
    h.put_after(run, ps[1].elements()[0]).unwrap();
    h.remove_node(ps[0]).unwrap();
    assert_eq!(text(body), "onetwo");
    ws.verify().unwrap();
}

#[test]
fn region_refuses_outside() {
    let (ws, body) = open();
    let ps = paras(body);
    let h = ws.range(DOC_PART, "p0", ps[0], ps[0]).unwrap();
    fails(h.remove_node(ps[1]), err_outside());
    fails(h.append(ps[1], ps[0].elements()[0]), err_outside());
    fails(ws.range(DOC_PART, "x", ps[0], body), err_region());
    // A change outside the region by any other means fails Verify.
    ps[1].set_attr("w:rsidR", "1").unwrap();
    fails(ws.verify(), plan::err_undeclared());
}

#[test]
fn story_and_private() {
    let (ws, body) = open();
    let h = ws.story(DOC_PART, "body", body);
    let ps = paras(body);
    h.prepend(body, ps[1]).unwrap();
    h.ensure_in(ps[0], &w("pPr")).unwrap();
    ws.verify().unwrap();
    fails(h.put_before(body, ps[0]), err_outside());
    let d = ooxml_tree::parse(DOCUMENT.as_bytes()).unwrap();
    let pb = d.root().unwrap().elements()[0];
    let ph = private(&wml(), pb);
    ph.remove_node(paras(pb)[0]).unwrap();
    assert_eq!(paras(pb).len(), 1, "private edit did not apply");
}

#[test]
fn placement_with_unknown_siblings() {
    let (ws, body) = open();
    let p = paras(body)[0];
    let h = ws.story(DOC_PART, "body", body);
    // A paragraph whose only elements are unknown extensions: the new
    // pPr goes first, ahead of them; nothing is refused or moved.
    let ext = parse_at(&ws, p, r#"<x:ext xmlns:x="urn:x"/>"#);
    h.remove_node(p.elements()[0]).unwrap();
    ws.insert(DOC_PART, into(p), ext, &[]).unwrap();
    h.ensure_in(p, &w("pPr")).unwrap();
    assert_eq!(xml(p), r#"<w:p><w:pPr/><x:ext xmlns:x="urn:x"/></w:p>"#);
    // SlotEnd and AppendEach place runs after the known pPr and the
    // unknown element attached to it.
    ws.target(DOC_PART, "p", &[p])
        .append_each(&path(&[]), &w("r"), &[])
        .unwrap();
    assert_eq!(
        xml(p),
        r#"<w:p><w:pPr/><x:ext xmlns:x="urn:x"/><w:r/></w:p>"#
    );
    fails(h.ensure_in(p, &w("tbl")), err_not_a_child());
}
