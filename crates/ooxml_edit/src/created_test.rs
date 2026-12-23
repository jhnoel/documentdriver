use crate::edit_test::*;
use crate::*;
use ooxml_tree::Node;
use std::collections::HashSet;

/// Read after every step with one cursor, CreatedNew gives each element at
/// the step CreatedIn first lists it, also one that was out of the tree,
/// inside another created element or recorded in another part before; and
/// a caller that starts later gets what CreatedIn lists.
#[test]
fn created_new() {
    let (ws, body) = open();
    let p = paras(body)[0];
    let h = ws.target(DOC_PART, "p", &[p]);
    let r = p.elements()[0];
    let added = parse_at(&ws, body, "<w:p><w:r><w:t>new</w:t></w:r></w:p>");
    let seq = |n: &Node| ws.created.borrow()[n].seq;
    let (mut read, mut seen) = (Cursor::default(), HashSet::new());
    let mut check = |step: &str, again: Option<Node>| {
        if let Some(n) = again {
            seen.remove(&n);
        }
        let list = ws.created_in(DOC_PART).unwrap();
        assert!(list.is_sorted_by_key(seq), "{step}: not in creation order");
        let sorted = |mut got: Vec<Node>| {
            got.sort_by_key(seq);
            got.dedup();
            got
        };
        let first = ws.created_new(DOC_PART, &mut Cursor::default()).unwrap();
        assert!(sorted(first) == list, "{step}: a new cursor");
        let got = sorted(ws.created_new(DOC_PART, &mut read).unwrap());
        let want: Vec<Node> = list.into_iter().filter(|&n| seen.insert(n)).collect();
        assert!(got == want, "{step}: one cursor");
        got.len()
    };
    let attrs = [["w:id", "1"], ["w:author", "a"]].map(|a| a.map(str::to_string));
    let ins = h.wrap(r, r, &w("ins"), &attrs).unwrap();
    assert_eq!(check("wrap", None), 1);
    let half = h.split_at(r, r.children().len() as i64, None).unwrap();
    assert_eq!(check("split inside the wrapper", None), 0);
    ws.insert(DOC_PART, into(body), added, &[]).unwrap();
    assert_eq!(check("insert", None), 1);
    body.remove_child(added).unwrap();
    assert_eq!(check("remove", None), 0);
    h.ensure(&path(&[]), &w("pPr")).unwrap();
    assert_eq!(check("ensure", None), 1);
    h.unwrap(ins).unwrap();
    assert_eq!(check("unwrap: the half is the outermost now", None), 1);
    ws.insert(DOC_PART, before(p), added, &[]).unwrap();
    assert_eq!(check("insert again", None), 0);
    ws.record("/word/other.xml", &[half]);
    assert_eq!(check("recorded in another part", None), 0);
    ws.record(DOC_PART, &[half]);
    assert_eq!(check("recorded back, where it is new again", Some(half)), 1);
}
