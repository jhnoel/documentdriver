use super::*;

/// child_names lists the qualified names of e's element children.
fn child_names(e: Option<Node>) -> String {
    e.unwrap()
        .elements()
        .iter()
        .map(|c| c.name())
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn ensure_places_by_schema_order() {
    let w = workspace();
    let h = target(&w, "slide1#11"); // spPr: xfrm prstGeom
    assert!(child_names(h.find(&sp_pr())).starts_with("a:xfrm a:prstGeom"));
    for local in ["ln", "solidFill", "extLst", "effectLst"] {
        h.ensure(&sp_pr(), &a(local)).unwrap();
    }
    assert_eq!(
        child_names(h.find(&sp_pr())),
        "a:xfrm a:prstGeom a:solidFill a:ln a:effectLst a:extLst"
    );
    // Ensuring an existing child changes nothing.
    let b = h.elem(0).bytes();
    h.ensure(&sp_pr(), &a("ln")).unwrap();
    assert_eq!(b, h.elem(0).bytes());
    want_verify(&w, "");
}

#[test]
fn ensure_replaces_within_choice() {
    let w = workspace();
    let h = target(&w, "slide1#50"); // custGeom
    h.ensure(&sp_pr(), &a("prstGeom")).unwrap();
    let got = child_names(h.find(&sp_pr()));
    assert!(
        !got.contains("custGeom") && got.contains("a:prstGeom"),
        "{got}"
    );
    let n = h.find(&path(&[p("spPr"), a("prstGeom")])).unwrap();
    assert!(n.elements().is_empty() && n.attrs().is_empty());
}

#[test]
fn ensure_rejects() {
    let w = workspace();
    let h = target(&w, "slide1#10");
    let g = target(&w, "slide1#20");
    for (h, parent, child, err) in [
        (&h, path(&[p("txBody")]), a("p"), err_repeated()),
        (&h, sp_pr(), a("chOff"), err_not_a_child()),
        (
            &h,
            path(&[p("spPr"), a("xfrm")]),
            a("chOff"),
            err_not_a_child(),
        ),
        (
            &h,
            path(&[p("nvSpPr"), p("nvPr")]),
            p("ph"),
            err_unknown_parent(),
        ),
        (&h, path(&[p("spPr"), a("nope")]), a("x"), err_branch()),
        (&g, path(&[]), p("sp"), err_repeated()),
    ] {
        want_err(h.ensure(&parent, &child), err, "");
    }
    // A group's transform has a child space; a shape's does not.
    g.ensure(&path(&[p("grpSpPr"), a("xfrm")]), &a("chOff"))
        .unwrap();
}

/// A parent whose only elements are unknown to the schema table takes the
/// new child first, ahead of them (extensions come last in every content
/// model); the unknown element is kept.
#[test]
fn ensure_beside_unknown() {
    let w = workspace();
    let h = target(&w, "slide1#10");
    let sp = h.find(&sp_pr()).unwrap();
    for c in sp.elements() {
        c.remove().unwrap();
    }
    let unknown = ooxml_tree::new_element("urn:x", "x", "thing").unwrap();
    sp.append_child(unknown).unwrap();
    h.ensure(&sp_pr(), &a("xfrm")).unwrap();
    let els = sp.elements();
    assert!(els.len() == 2 && els[0].local() == "xfrm" && els[1] == unknown);
}

#[test]
fn ensure_every_branch() {
    let w = workspace();
    let h = target(&w, "slide1#30");
    h.ensure(&sp_pr(), &a("ln")).unwrap();
    for i in 0..h.branches() {
        assert!(
            h.find_in(i, &path(&[p("spPr"), a("ln")])).is_some(),
            "branch {i}"
        );
    }
    want_verify(&w, "");
}
