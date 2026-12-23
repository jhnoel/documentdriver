use crate::edit_test::*;
use crate::*;
use ooxml_tree::{Document, Node};
use std::rc::Rc;

/// ORIGINALS_DOC has a paragraph whose attributes and property element are
/// written in forms a codec would not choose (single quotes, a character
/// reference, extra spacing).
const ORIGINALS_DOC: &str = concat!(
    r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
    "\n",
    r#"<w:document xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"><w:body>"#,
    r#"<w:p w:rsidR='00A1'  w:rsidP="&#x30;0B2"><w:pPr><w:jc  w:val='left'/></w:pPr><w:r><w:t>one</w:t></w:r></w:p>"#,
    r#"<w:sectPr/></w:body></w:document>"#
);

/// open_originals returns a workspace over ORIGINALS_DOC, its document and
/// a target handle on its paragraph.
fn open_originals() -> (Rc<Workspace>, Document, Rc<Handle>) {
    let (ws, body) = open_with(ORIGINALS_DOC);
    let doc = ws.tree(DOC_PART).unwrap();
    let h = ws.target(DOC_PART, "p1", &[paras(body)[0]]);
    (ws, doc, h)
}

/// A value written and then written back as the value the input held is
/// restored to the input's bytes through the handle, on the branch element
/// and inside its content, and Verify holds the result to the write set.
#[test]
fn restore_attr_puts_input_back() {
    let (ws, doc, h) = open_originals();
    let p = h.elem(0);
    let jc = h.find(&path(&["pPr", "jc"])).unwrap();
    for (n, qname, orig) in [
        (p, "w:rsidR", "00A1"),
        (p, "w:rsidP", "00B2"),
        (jc, "w:val", "left"),
    ] {
        n.set_attr(qname, "FFFF").unwrap();
        assert_eq!(h.original_attr(n, qname).as_deref(), Some(orig), "{qname}");
        h.restore_attr(n, qname).unwrap();
    }
    assert_eq!(doc.bytes()[..], *ORIGINALS_DOC.as_bytes());
    ws.verify().unwrap();
}

/// An element the plan made has no original, and an element outside the
/// handle is not the handle's to restore.
#[test]
fn restore_attr_refuses() {
    let (_ws, doc, h) = open_originals();
    h.ensure(&path(&["pPr"]), &w("keepNext")).unwrap();
    let made = h.find(&path(&["pPr", "keepNext"])).unwrap();
    fails(h.restore_attr(made, "w:val"), err_not_input());
    assert_eq!(h.original_attr(made, "w:val"), None);
    let sect = doc.root().unwrap().elements()[0].elements()[1];
    fails(h.restore_attr(sect, "w:val"), err_outside());
    assert_eq!(h.original(made), None);
    fails(h.restore(made), err_not_input());
}

/// The original of an input element is its input bytes whatever the plan
/// did inside it; the original of an element that replaced one of the
/// input is that element's; Restore puts those bytes back, so the part
/// reads as the input's.
#[test]
fn original_and_restore() {
    let ppr = |h: &Handle| h.find(&path(&["pPr"])).unwrap();
    type Change<'a> = &'a dyn Fn(&Handle) -> Node;
    let changes: [(&str, Change); 3] = [
        ("unchanged", &ppr),
        ("content changed", &|h| {
            h.ensure(&path(&["pPr"]), &w("keepNext")).unwrap();
            h.set_attr(&path(&["pPr", "jc"]), "w:val", "center")
                .unwrap();
            ppr(h)
        }),
        ("replaced twice", &|h| {
            let n = h.replace_with_new(ppr(h), &w("pPr")).unwrap();
            h.replace_with_new(n, &w("pPr")).unwrap()
        }),
    ];
    for (name, change) in changes {
        let (ws, doc, h) = open_originals();
        let n = change(&h);
        assert_eq!(
            h.original(n),
            Some("<w:pPr><w:jc  w:val='left'/></w:pPr>"),
            "{name}"
        );
        let r = h.restore(n).unwrap();
        if name == "unchanged" {
            assert!(r == n, "Restore replaced an unchanged element");
        }
        assert_eq!(doc.bytes()[..], *ORIGINALS_DOC.as_bytes(), "{name}");
        ws.verify().unwrap();
    }
}
