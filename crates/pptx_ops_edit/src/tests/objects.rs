use super::*;

/// Every object of a slide with groups, repeated ids and
/// mc:AlternateContent, looked up with the list held and without.
#[test]
fn hold_objects() {
    let w = workspace();
    let l = w.objects(SLIDE1).unwrap();
    let mut visited = 0;
    walk_projected(w.sp_tree(SLIDE1).unwrap().1, &mut |_| {
        visited += 1;
        true
    });
    assert_eq!(l.nodes.len(), visited);
    for (ref_, e) in &l.nodes {
        assert_eq!(w.find(&ref_.part, &ref_.id, ref_.ord).unwrap(), *e);
    }
    let missing = || w.resolve_in(SLIDE1, "s4000~2").unwrap_err().to_string();
    let g = w.resolve("slide1#20").unwrap();
    let (kids, want) = (w.children(&g).unwrap(), missing());
    assert!(!kids.is_empty());
    let held = w.hold_objects(SLIDE1);
    assert_eq!(missing(), want);
    assert_eq!(w.children(&g).unwrap(), kids);
    drop(held);
    w.remove_object(&kids[0]).unwrap();
    assert!(w.kind(&kids[0]).is_err());
}
