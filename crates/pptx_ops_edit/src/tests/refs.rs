use super::*;

#[test]
fn resolve() {
    let w = workspace();
    for (addr, want, err) in [
        ("slide1#10", "slide1#10", None),
        ("slide1#s10", "slide1#10", None),
        ("slide1#40~2", "slide1#40~2", None),
        ("slide1.xml#21", "slide1#21", None),
        ("/ppt/slides/slide1.xml#30", "slide1#30", None),
        ("slide1#40~3", "", Some(err_no_object())),
        ("slide1#999", "", Some(err_no_object())),
        ("slide2#10", "", Some(err_bad_address())),
        ("slide1#10~0", "", Some(err_bad_address())),
        ("slide1", "", Some(err_bad_address())),
        ("slide1#slide1/s10", "", Some(err_bad_address())),
        ("slide1#s10~", "", Some(err_bad_address())),
    ] {
        let r = w.resolve(addr);
        match err {
            Some(err) => want_err(r, err, ""),
            None => {
                let r = r.unwrap();
                assert_eq!(
                    (r.key().as_str(), r.part().as_str()),
                    (want, SLIDE1),
                    "{addr}"
                );
            }
        }
    }
    let r = w.resolve("slide1#40~2").unwrap();
    assert_eq!(
        (r.short(), r.string(), r.id(), r.ord()),
        ("s40~2".into(), "slide1/s40~2".into(), "40".into(), 2)
    );
}

/// The plan grammar of an object id on a slide is s, the id as read shows
/// it, and ~n (n from 1) for the nth sharing it.
#[test]
fn object_ids() {
    for s in ["s17", "s17~2", "s-1", "szz"] {
        assert!(valid_object_id(s), "{s}");
    }
    for s in [
        "", "s", "17", "zz", "s17~", "s17~0", "s17~+1", "s17~x", "s17~2~3", "s1/s2", "s1#2",
        "s1:3", "$a",
    ] {
        assert!(!valid_object_id(s), "{s}");
    }
}

#[test]
fn aliases() {
    let w = workspace();
    want_err(
        w.resolve_in(SLIDE1, "$cache"),
        err_no_object(),
        "alias $cache is not bound (yet)",
    );
    let r = w.resolve("slide1#11").unwrap();
    let a = parse_alias("$cache").unwrap();
    w.bind(&a, &r).unwrap();
    assert_eq!(
        w.bind(&a, &r).unwrap_err().to_string(),
        "alias $cache is already bound"
    );
    assert_eq!(w.resolve_in(SLIDE1, "$cache").unwrap(), r);
    for bad in ["cache", "$", "$a b", "$é"] {
        assert!(parse_alias(bad).is_none(), "{bad}");
    }
}

#[test]
fn glue_is_explicit() {
    let w = workspace();
    assert_eq!(w.resolve_glue(SLIDE1, "10").unwrap().short(), "s10");
    let err = w.resolve_glue(SLIDE1, "40").unwrap_err();
    assert!(err.is(&err_ambiguous()));
    assert_eq!(
        err.to_string(),
        "ambiguous glue id: id 40 is shared by s40, s40~2"
    );
    want_err(
        w.resolve_glue(SLIDE1, "999"),
        err_no_object(),
        "(dangling glue)",
    );
}

/// The largest cNvPr id is 71, but a dangling connector is glued to id
/// 999: a new object must not take it. Ids in groups and in both branches
/// of mc:AlternateContent count too.
#[test]
fn next_id_scans_every_branch() {
    let w = workspace();
    assert_eq!(w.next_id(SLIDE1).unwrap(), "1000");
    assert_eq!(w.next_id(SLIDE1).unwrap(), "1001");
}

/// A slide holding the largest object id, or a number above it, has no free
/// one; no id is made up for a new object.
#[test]
fn next_id_exhausted() {
    for id in ["4294967295", "4294967296", "9223372036854775807"] {
        let slide = format!(
            r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:nvGrpSpPr><p:cNvPr id="{id}" name=""/></p:nvGrpSpPr></p:spTree></p:cSld></p:sld>"#
        );
        let w = deck("diagram", &[(SLIDE1, slide)]);
        assert!(w.next_id(SLIDE1).is_err(), "largest id {id}");
    }
}

/// An id only the timing tree still names (spid) is not given to a new
/// object; the spid of a control and of an embedded object names a VML shape
/// and does not count.
#[test]
fn next_id_passes_animation_targets() {
    let legacy = r#"<p:oleObj spid="77"/><p:control spid="1026"/>"#;
    let timing = r#"<p:timing><p:tnLst><p:spTgt spid="9"/></p:tnLst><p:bldLst><p:bldP spid=" 12 " grpId="0"/></p:bldLst></p:timing>"#;
    for (markup, want) in [
        (legacy.to_string(), "4"),
        (format!("{legacy}{timing}"), "13"),
    ] {
        let slide = format!(
            r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:cNvPr id="3"/></p:spTree></p:cSld>{markup}</p:sld>"#
        );
        let w = deck("minimal", &[(SLIDE1, slide)]);
        assert_eq!(w.next_id(SLIDE1).unwrap(), want, "{markup}");
    }
}

/// An animation target that holds the largest object id does not use up the
/// ids; the new ones are the lowest no object, connector or animation names.
/// A larger spid does not count.
#[test]
fn next_id_below_an_animation_target() {
    for (spid, want) in [
        ("4294967295", ["2", "4", "7"]),
        ("4294967296", ["7", "8", "9"]),
        ("9223372036854775807", ["7", "8", "9"]),
    ] {
        let slide = format!(
            r#"<p:sld xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main"><p:cSld><p:spTree><p:cNvPr id="1"/><p:cNvPr id="3"/><p:stCxn id="5"/></p:spTree></p:cSld><p:timing><p:spTgt spid="6"/><p:spTgt spid="{spid}"/></p:timing></p:sld>"#
        );
        let w = deck("minimal", &[(SLIDE1, slide)]);
        assert_eq!([(); 3].map(|()| w.next_id(SLIDE1).unwrap()), want, "{spid}");
    }
}
