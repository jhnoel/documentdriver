use super::*;

#[test]
fn accepts_declared_edits() {
    let w = workspace();
    target(&w, "slide1#10")
        .set_attr(&path_off(), "x", "1")
        .unwrap();
    // a group's own transform
    target(&w, "slide1#20")
        .set_attr(&path(&[p("grpSpPr"), a("xfrm"), a("off")]), "x", "1")
        .unwrap();
    want_verify(&w, "");
}

#[test]
fn rejects_untargeted_object() {
    let w = workspace();
    target(&w, "slide1#10")
        .set_attr(&path_off(), "x", "1")
        .unwrap();
    // A sneaky edit of a neighbour, nested in a group.
    at(raw(&w, "slide1#21"), &path_off())
        .set_attr("x", "7")
        .unwrap();
    want_verify(&w, "object s21");
}

/// A value set and set back is not a change: bytes are compared.
#[test]
fn accepts_a_value_set_back() {
    let w = workspace();
    target(&w, "slide1#10");
    let n = at(raw(&w, "slide1#11"), &path_off());
    for v in ["7", "3810000"] {
        n.set_attr("x", v).unwrap();
    }
    want_verify(&w, "");
}

#[test]
fn group_target_does_not_cover_children() {
    let w = workspace();
    target(&w, "slide1#20");
    raw(&w, "slide1#21").remove().unwrap();
    want_verify(&w, "object s21 at byte");
}

#[test]
fn removal_needs_container() {
    let w = workspace();
    target(&w, "slide1#40~2");
    raw(&w, "slide1#40~2").remove().unwrap();
    want_verify(&w, "p:spTree");
    w.slide_container(SLIDE1).unwrap();
    want_verify(&w, "");
}

#[test]
fn container_own_content() {
    let w = workspace();
    w.slide_container(SLIDE1).unwrap();
    let (_, st) = w.sp_tree(SLIDE1).unwrap();
    st.find(pptx_derive::DML[0], "off")
        .unwrap()
        .set_attr("x", "5")
        .unwrap();
    want_verify(&w, "declared container but its own content changed");
}

#[test]
fn rejects_undeclared_part() {
    let w = workspace();
    let root = w.tree("/ppt/presentation.xml").unwrap().root().unwrap();
    root.set_attr("saveSubsetFonts", "1").unwrap();
    want_verify(&w, "part /ppt/presentation.xml changed");
    w.declare_part("/ppt/presentation.xml");
    want_verify(&w, "");
}

#[test]
fn rejects_slide_root_change() {
    let w = workspace();
    target(&w, "slide1#10");
    w.tree(SLIDE1)
        .unwrap()
        .root()
        .unwrap()
        .set_attr("show", "0")
        .unwrap();
    want_verify(&w, "p:sld");
}

#[test]
fn handle_applies_to_every_branch() {
    let w = workspace();
    let h = target(&w, "slide1#30");
    let parent = |h: &Handle, i| h.elem(i).parent().unwrap().local();
    assert_eq!(
        (h.branches(), parent(&h, 0), parent(&h, 1)),
        (2, "Choice", "Fallback")
    );
    h.set_attr(&path_off(), "x", "1").unwrap();
    for i in 0..2 {
        assert_eq!(h.find_in(i, &path_off()).unwrap().attr("x").unwrap(), "1");
    }
    want_verify(&w, "");
    // The projected branch of an unsupported Choice is the Fallback.
    let h31 = target(&w, "slide1#31");
    assert_eq!((h31.branches(), parent(&h31, 0)), (2, "Fallback"));
}

#[test]
fn handle_fails_when_a_branch_lacks_the_path() {
    let w = workspace();
    let h = target(&w, "slide1#30");
    // Remove the Fallback's transform behind the handle's back.
    h.find_in(1, &path(&[p("spPr"), a("xfrm")]))
        .unwrap()
        .remove()
        .unwrap();
    want_err(h.set_attr(&path_off(), "x", "1"), err_branch(), "");
    assert_ne!(h.find(&path_off()).unwrap().attr("x").unwrap(), "1");
}

#[test]
fn path_does_not_enter_other_objects() {
    let w = workspace();
    let g = target(&w, "slide1#20");
    assert!(
        g.set_attr(&path(&[p("sp"), p("spPr")]), "bwMode", "auto")
            .is_err()
    );
}

#[test]
fn parent_map() {
    let pm = target(&workspace(), "slide1#21").parent_map(0).unwrap();
    assert!(pm.flip_h && !pm.flip_v);
}
