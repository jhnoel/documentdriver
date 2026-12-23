use super::*;

const FRAG: &[u8] = br#"<p:sp><p:nvSpPr><p:cNvPr id="0" name="n"/><p:cNvSpPr/><p:nvPr/></p:nvSpPr><p:spPr/></p:sp>"#;
const GROUP: &[u8] = br#"<p:grpSp><p:nvGrpSpPr><p:cNvPr id="0" name="g"/><p:cNvGrpSpPr/><p:nvPr/></p:nvGrpSpPr><p:grpSpPr/></p:grpSp>"#;

fn frag_ns() -> BTreeMap<String, String> {
    BTreeMap::from([
        ("p".into(), pptx_derive::PML[0].into()),
        ("a".into(), pptx_derive::DML[0].into()),
    ])
}

/// order lists the ids of a container's objects (and "ac" for
/// mc:AlternateContent) in document order.
fn order(c: Node) -> String {
    let name = |e: Node| {
        if is_ac(e) {
            "ac".into()
        } else if is_object(e) {
            object_id(e)
        } else {
            e.local().to_string()
        }
    };
    c.elements()
        .into_iter()
        .map(name)
        .collect::<Vec<_>>()
        .join(" ")
}

#[test]
fn insert_anchors() {
    let w = workspace();
    let r10 = w.resolve("slide1#10").unwrap();
    let r20 = w.resolve("slide1#20").unwrap();
    let r21 = w.resolve("slide1#21").unwrap();
    for (at, want) in [
        (front(), "71 NEW"),
        (back(), "grpSpPr NEW 2"),
        (before(&r10), "3 NEW 10"),
        (after(&r10), "10 NEW 11"),
        (after(&r21), "21 NEW 22"), // into the group
        (in_front(&r20), "24 NEW"),
        (in_back(&r20), "grpSpPr NEW 21"),
    ] {
        let r = w.insert_object(SLIDE1, FRAG, &frag_ns(), &at).unwrap();
        let got =
            order(w.find(&r.part, &r.id, r.ord).unwrap().parent().unwrap()).replace(&r.id, "NEW");
        assert!(got.contains(want), "{at:?}: {got}, want {want}");
    }
    want_verify(&w, "");
}

#[test]
fn insert_new_ids() {
    let w = workspace();
    // the fixture's dangling glue names 999
    assert_eq!(
        w.insert_object(SLIDE1, FRAG, &frag_ns(), &front())
            .unwrap()
            .id(),
        "1000"
    );
    assert_eq!(
        w.insert_object(SLIDE1, FRAG, &frag_ns(), &front())
            .unwrap()
            .id(),
        "1001"
    );
    let err = w
        .insert_object(SLIDE1, br#"<a:off x="0" y="0"/>"#, &frag_ns(), &front())
        .unwrap_err();
    assert_eq!(
        err.to_string(),
        "fragment is not a single p:sp, p:cxnSp, p:pic or p:grpSp element"
    );
}

#[test]
fn move_object() {
    let w = workspace();
    let (_, st) = w.sp_tree(SLIDE1).unwrap();
    let start = order(st);
    let r10 = w.resolve("slide1#10").unwrap();
    let r11 = w.resolve("slide1#11").unwrap();
    // Already there: nothing changes.
    w.move_object(&r10, &before(&r11)).unwrap();
    assert!(!st.modified());
    w.move_object(&r10, &front()).unwrap();
    assert!(order(st).ends_with("71 10"));
    w.move_object(&r10, &after(&r11)).unwrap();
    assert_eq!(order(st), start.replacen("10 11", "11 10", 1));
    let r21 = w.resolve("slide1#21").unwrap();
    // never out of its group
    assert!(
        w.move_object(&r21, &after(&r10))
            .unwrap_err()
            .to_string()
            .contains("are in different containers")
    );
    w.move_object(&r21, &front()).unwrap(); // front of its group
    assert!(order(raw(&w, "slide1#20")).ends_with("24 21"));
    want_verify(&w, "");
}

#[test]
fn remove_and_duplicate_in_alternate_content() {
    let w = workspace();
    let (_, st) = w.sp_tree(SLIDE1).unwrap();
    let r30 = w.resolve("slide1#30").unwrap();
    let cp = w
        .duplicate_object(&r30, &mut || {
            "{00000000-0000-4000-8000-000000000000}".into()
        })
        .unwrap();
    assert!(order(st).contains("ac ac ac"));
    assert_eq!(
        w.created_objects(SLIDE1).unwrap(),
        BTreeMap::from([(cp.clone(), r30.clone())])
    );
    // Both branches of the copy carry the new id.
    assert_eq!(w.target(&cp).unwrap().branches(), 2);
    w.remove_object(&r30).unwrap();
    want_err(
        w.resolve("slide1#30"),
        err_no_object(),
        "slide1 has no object s30",
    );
    assert_eq!(
        w.created_objects(SLIDE1).unwrap(),
        BTreeMap::from([(cp, Ref::default())])
    );
    want_verify(&w, "");
}

#[test]
fn duplicate_remaps_inner_glue() {
    let w = workspace();
    let r20 = w.resolve("slide1#20").unwrap();
    let cp = w.duplicate_object(&r20, &mut || "{G}".into()).unwrap();
    let s = text(w.find(&cp.part, &cp.id, cp.ord).unwrap().bytes());
    // Group 20 holds 21, 22, 23 (glued 21:3 -> 22:2) and 24: ids 1000..1004.
    for want in [
        r#"id="1000" name="Flipped group""#,
        r#"id="1001" name="Left""#,
        r#"<a:stCxn id="1001" idx="3"/><a:endCxn id="1002" idx="2"/>"#,
    ] {
        assert!(s.contains(want), "copy lacks {want}:\n{s}");
    }
    want_verify(&w, "");
}

#[test]
fn group_and_ungroup() {
    let w = workspace();
    let (_, st) = w.sp_tree(SLIDE1).unwrap();
    let start = order(st);
    let refs = [
        w.resolve("slide1#11").unwrap(),
        w.resolve("slide1#10").unwrap(),
    ];
    let g = w.group_objects(SLIDE1, &refs, GROUP, &frag_ns()).unwrap();
    assert_eq!(order(st), start.replacen("10 11", &g.id, 1));
    assert_eq!(w.children(&g).unwrap(), [refs[1].clone(), refs[0].clone()]);
    w.ungroup(&g).unwrap();
    assert_eq!(order(st), start);
    want_verify(&w, "");

    let twice = [refs[0].clone(), refs[0].clone()];
    let err = w
        .group_objects(SLIDE1, &twice, GROUP, &frag_ns())
        .unwrap_err();
    assert_eq!(err.with_as(|e: &MemberError| e.index), Some(1));
    assert_eq!(
        err.to_string(),
        "slide1/s11 is named twice (also as object 1 of the list); name each object once"
    );
    assert_eq!(
        w.group_objects(SLIDE1, &[], GROUP, &frag_ns())
            .unwrap_err()
            .to_string(),
        "no objects to group"
    );
}

#[test]
fn append_each() {
    let attrs = |a: &[(&str, &str)]| {
        a.iter()
            .map(|(n, v)| [n.to_string(), v.to_string()])
            .collect::<Vec<_>>()
    };
    let w = workspace();
    let h = target(&w, "slide1#13"); // bentConnector3 with adj1
    let av = path(&[p("spPr"), a("prstGeom"), a("avLst")]);
    h.append_each(
        &av,
        &a("gd"),
        &attrs(&[("name", "adj2"), ("fmla", "val 1")]),
    )
    .unwrap();
    assert_eq!(
        text(h.find(&av).unwrap().bytes()),
        r#"<a:avLst><a:gd name="adj1" fmla="val 25000"/><a:gd name="adj2" fmla="val 1"/></a:avLst>"#
    );
    assert!(h.append_each(&sp_pr(), &a("ln"), &[]).is_err());
    // Colour modifiers: a repeated choice inside schemeClr.
    let h11 = target(&w, "slide1#11");
    let clr = path(&[p("spPr"), a("solidFill"), a("schemeClr")]);
    h11.append_each(&clr, &a("alpha"), &attrs(&[("val", "50000")]))
        .unwrap();
    assert!(
        text(h11.find(&clr).unwrap().bytes())
            .ends_with(r#"<a:lumOff val="25000"/><a:alpha val="50000"/></a:schemeClr>"#)
    );
    let gd = |name, fmla| attrs(&[("name", name), ("fmla", fmla)]);
    h.append_all(&av, &a("gd"), &[gd("adj3", "val 3"), gd("adj3", "val 4")])
        .unwrap();
    // Of two guides alike the first is set, to the last formula given.
    let guides = [("adj3", "val 5"), ("adj1", "val 7"), ("adj3", "val 6")];
    h.set_guides(&av, &attrs(&guides)).unwrap();
    assert_eq!(
        text(h.find(&av).unwrap().bytes()),
        r#"<a:avLst><a:gd name="adj1" fmla="val 7"/><a:gd name="adj2" fmla="val 1"/><a:gd name="adj3" fmla="val 6"/><a:gd name="adj3" fmla="val 4"/></a:avLst>"#
    );
    assert!(
        h.set_guides(&av, &attrs(&[("adj9", "val 7")]))
            .unwrap_err()
            .to_string()
            .contains("has no guide \"adj9\" in branch 0")
    );
    want_verify(&w, "");
}

/// Elements appended together stand where they do appended one by one,
/// beside elements the schema table does not know.
#[test]
fn append_all_beside_unknown() {
    let av = path(&[p("spPr"), a("prstGeom"), a("avLst")]);
    let names = ["a", "b", "c"].map(|n| vec![["name".to_string(), n.to_string()]]);
    let [together, one_by_one] = [true, false].map(|together| {
        let h = target(&workspace(), "slide1#13");
        let lst = h.find(&av).unwrap();
        for c in lst.elements() {
            c.remove().unwrap();
        }
        for _ in 0..2 {
            let unknown = ooxml_tree::new_element("urn:x", "x", "thing").unwrap();
            lst.append_child(unknown).unwrap();
        }
        if together {
            h.append_all(&av, &a("gd"), &names).unwrap();
        } else {
            for attrs in &names {
                h.append_each(&av, &a("gd"), attrs).unwrap();
            }
        }
        text(lst.bytes())
    });
    assert_eq!(together, one_by_one);
    assert_eq!(together.matches("<a:gd ").count(), 3);
}
