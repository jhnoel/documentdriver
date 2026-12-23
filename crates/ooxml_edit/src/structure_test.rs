use crate::edit_test::*;
use crate::*;
use ooxml_tree::Node;
use std::rc::Rc;

/// para returns a handle on the i-th paragraph of the test document.
fn para(i: usize) -> (Rc<Workspace>, Rc<Handle>, Node) {
    let (ws, body) = open();
    let p = paras(body)[i];
    let h = ws.target(DOC_PART, "p", &[p]);
    (ws, h, p)
}

#[test]
fn split_at_keeps_properties() {
    let (ws, h, p) = para(0);
    let r = p.elements()[0];
    // Give the run properties and a second text through the core.
    h.ensure(&path(&["r"]), &w("rPr")).unwrap();
    let t0 = r.elements()[1];
    let right = h.split_text(t0, 1).unwrap();
    let at = r.children().iter().position(|&c| c == right).unwrap();
    let r2 = h
        .split_at(r, at as i64, Some(&mut |c| W_NS.is(c, "rPr")))
        .unwrap();
    assert_eq!(
        xml(p),
        "<w:p><w:r><w:rPr/><w:t>o</w:t></w:r><w:r><w:rPr/><w:t>ne</w:t></w:r></w:p>"
    );
    for n in [r2, right, r2.elements()[0], r2.elements()[1]] {
        assert!(ws.created(n), "{} not recorded as created", n.name());
    }
    for n in [p, r, t0] {
        assert!(!ws.created(n), "existing {} recorded as created", n.name());
    }
    assert!(
        ws.source_of(r2) == Some(r) && ws.source_of(right) == Some(t0),
        "splits without their source"
    );
    ws.verify().unwrap();
    // rPr (Ensure); the right w:t sits inside the new run.
    let list: Vec<&str> = ws
        .created_in(DOC_PART)
        .unwrap()
        .into_iter()
        .map(Node::name)
        .collect();
    assert_eq!(list, ["w:rPr", "w:r"]);
}

#[test]
fn wrap_unwrap_rename() {
    let (ws, h, p) = para(0);
    let r = p.elements()[0];
    let attrs = [["w:id", "1"], ["w:author", "a"]].map(|a| a.map(str::to_string));
    let ins = h.wrap(r, r, &w("ins"), &attrs).unwrap();
    h.rename(r.elements()[0], "delText").unwrap();
    h.rename(ins, "del").unwrap();
    assert_eq!(
        xml(p),
        r#"<w:p><w:del w:id="1" w:author="a"><w:r><w:delText>one</w:delText></w:r></w:del></w:p>"#
    );
    h.unwrap(ins).unwrap();
    h.set_text(r.elements()[0], "x & y").unwrap();
    assert_eq!(
        xml(p),
        "<w:p><w:r><w:delText>x &amp; y</w:delText></w:r></w:p>"
    );
    ws.verify().unwrap();
}

#[test]
fn verbs_stay_inside_the_handle() {
    let (ws, body) = open();
    let ps = paras(body);
    let h = ws.target(DOC_PART, "p0", &[ps[0]]);
    let other = ps[1].elements()[1]; // the second paragraph's run
    fails(h.split_at(other, 0, None), err_outside());
    fails(h.rename(ps[0], "tbl"), err_outside());
    let t = ps[0].elements()[0].elements()[0];
    assert!(
        h.split_text(t, 0).is_err(),
        "split at the start of the text"
    );
    assert!(h.split_text(t, 3).is_err(), "split at the end of the text");
    assert!(
        !ps[0].modified() && !ps[1].modified(),
        "a refused verb changed the document"
    );
}

#[test]
fn created_by_insert_and_removed() {
    let (ws, body) = open();
    let n = parse_at(&ws, body, "<w:p><w:r><w:t>new</w:t></w:r></w:p>");
    let pos = ws
        .slot_end(body, "w:CT_Body", &w("p"), true, None, None)
        .unwrap();
    ws.insert(DOC_PART, pos, n, &[]).unwrap();
    assert!(
        ws.created(n.elements()[0]),
        "run of an inserted paragraph not created"
    );
    ws.delete(DOC_PART, n).unwrap();
    assert!(
        ws.created_in(DOC_PART).unwrap().is_empty(),
        "removed unit still listed"
    );
}

/// Splits outside the element or the text fail with Go's messages.
#[test]
fn split_bounds() {
    let (_ws, h, p) = para(0);
    let r = p.elements()[0];
    for at in [-1, 2] {
        assert_eq!(
            h.split_at(r, at, None).unwrap_err().to_string(),
            format!("edit: split of w:r at {at}: out of range")
        );
    }
    let t = r.elements()[0];
    h.set_text(t, "é!").unwrap();
    for off in [-1, 1, 9] {
        let want = format!(
            "edit: text split of w:t at byte {off} of 3: not inside the text on a character boundary"
        );
        assert_eq!(h.split_text(t, off).unwrap_err().to_string(), want);
    }
}
