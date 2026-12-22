use super::*;

const NS: &str = r#"xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main" xmlns:p="http://schemas.openxmlformats.org/presentationml/2006/main" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006""#;

/// Parses an element, with NS declared on it.
fn el(s: &str) -> Node {
    let i = s.find([' ', '>', '/']).unwrap();
    parse(&format!("{} {NS}{}", &s[..i], &s[i..]))
}

fn scheme() -> Scheme {
    parse_scheme(el(r#"<a:clrScheme name="Office">
<a:dk1><a:sysClr val="windowText" lastClr="000000"/></a:dk1>
<a:lt1><a:sysClr val="window" lastClr="FFFFFF"/></a:lt1>
<a:dk2><a:srgbClr val="44546A"/></a:dk2>
<a:lt2><a:srgbClr val="E7E6E6"/></a:lt2>
<a:accent1><a:srgbClr val="4472C4"/></a:accent1>
<a:accent2><a:srgbClr val="ED7D31"/></a:accent2>
</a:clrScheme>"#))
}

fn resolve(m: &ClrMap, s: &str, ph: Option<&Color>) -> gostd::Result<Resolved> {
    scheme().resolve(&parse_color(el(s)).unwrap(), m, ph)
}

#[test]
fn resolve_colors() {
    let m = parse_clr_map(el(
        r#"<p:clrMap bg1="lt1" tx1="dk1" bg2="lt2" tx2="dk2" accent1="accent1" accent2="accent2"/>"#,
    ));
    for (s, hex) in [
        (r#"<a:srgbClr val="ff0000"/>"#, "FF0000"),
        (r#"<a:schemeClr val="accent1"/>"#, "4472C4"),
        (r#"<a:schemeClr val="tx1"/>"#, "000000"),
        (r#"<a:schemeClr val="bg2"/>"#, "E7E6E6"),
        (r#"<a:sysClr val="window" lastClr="FFFFFF"/>"#, "FFFFFF"),
        (r#"<a:prstClr val="red"/>"#, "FF0000"),
        (r#"<a:hslClr hue="0" sat="100000" lum="50000"/>"#, "FF0000"),
        (r#"<a:scrgbClr r="100000" g="0" b="0"/>"#, "FF0000"),
        // Luminance modifiers in HSL (LibreOffice's method).
        (
            r#"<a:schemeClr val="accent1"><a:lumMod val="75000"/></a:schemeClr>"#,
            "2F5597",
        ),
        (
            r#"<a:schemeClr val="accent1"><a:lumMod val="60000"/><a:lumOff val="40000"/></a:schemeClr>"#,
            "8FAADC",
        ),
        (
            r#"<a:schemeClr val="bg1"><a:lumMod val="85000"/></a:schemeClr>"#,
            "D9D9D9",
        ),
        // Shade and tint in linear RGB with gamma 2.3.
        (
            r#"<a:srgbClr val="FFFFFF"><a:shade val="0"/></a:srgbClr>"#,
            "000000",
        ),
        (
            r#"<a:srgbClr val="000000"><a:tint val="0"/></a:srgbClr>"#,
            "FFFFFF",
        ),
        // The linear-RGB round trip truncates, as in LibreOffice.
        (
            r#"<a:srgbClr val="808080"><a:tint val="100000"/></a:srgbClr>"#,
            "7F7F7F",
        ),
        (r#"<a:srgbClr val="FF0000"><a:comp/></a:srgbClr>"#, "00FFFF"),
        (r#"<a:srgbClr val="FF0000"><a:inv/></a:srgbClr>"#, "00FFFF"),
    ] {
        assert_eq!(resolve(&m, s, None).unwrap().hex, hex, "{s}");
    }
    let r = resolve(
        &m,
        r#"<a:srgbClr val="FF0000"><a:alpha val="40000"/></a:srgbClr>"#,
        None,
    )
    .unwrap();
    assert_eq!((r.alpha, r.hex.as_str()), (0.4, "FF0000"));
    // A colour map that swaps light and dark.
    let inv = ClrMap(
        [("bg1", "dk1"), ("tx1", "lt1")]
            .map(|(k, v)| (k.into(), v.into()))
            .into(),
    );
    assert_eq!(
        resolve(&inv, r#"<a:schemeClr val="tx1"/>"#, None)
            .unwrap()
            .hex,
        "FFFFFF"
    );
}

#[test]
fn resolve_ph_clr() {
    let ph = parse_color(el(
        r#"<a:schemeClr val="accent1"><a:lumMod val="75000"/></a:schemeClr>"#,
    ));
    // The style entry's own modifiers follow the reference colour's.
    let s = r#"<a:schemeClr val="phClr"/>"#;
    assert_eq!(
        resolve(&ClrMap::default(), s, ph.as_ref()).unwrap().hex,
        "2F5597"
    );
    assert!(
        resolve(&ClrMap::default(), s, None)
            .unwrap_err()
            .is(&err_ph_clr())
    );
}

#[test]
fn resolve_failures() {
    for (s, want) in [
        (r#"<a:schemeClr val="accent6"/>"#, err_unresolved_scheme()),
        (r#"<a:sysClr val="window"/>"#, err_sys_no_last_clr()),
        (r#"<a:prstClr val="noSuch"/>"#, err_unknown_preset()),
    ] {
        assert!(
            resolve(&ClrMap::default(), s, None).unwrap_err().is(&want),
            "{s}"
        );
    }
    let c = parse_color(el(r#"<a:hslClr hue="x" sat="0" lum="0"/>"#)).unwrap();
    assert!(!c.invalid.is_empty());
    assert!(
        Scheme::default()
            .resolve(&c, &ClrMap::default(), None)
            .is_err()
    );
}

#[test]
fn select_mc_branch() {
    let b = select_branch(el(r#"<mc:AlternateContent>
<mc:Choice xmlns:am3d="http://schemas.microsoft.com/office/drawing/2017/model3d" Requires="am3d"><p:sp/></mc:Choice>
<mc:Choice xmlns:p14="http://schemas.microsoft.com/office/powerpoint/2010/main" xmlns:a14="http://schemas.microsoft.com/office/drawing/2010/main" Requires="p14 a14"><p:pic/></mc:Choice>
<mc:Fallback><p:graphicFrame/></mc:Fallback></mc:AlternateContent>"#));
    assert!(!b.fallback && b.requires == "p14 a14" && b.unsupported.len() == 1);
    assert_eq!(b.node.unwrap().elements()[0].local(), "pic");
    let b = select_branch(el(r#"<mc:AlternateContent>
<mc:Choice xmlns:x="urn:unknown" Requires="x"><p:sp/></mc:Choice>
<mc:Choice Requires="undeclared"><p:sp/></mc:Choice>
<mc:Fallback><p:graphicFrame/></mc:Fallback></mc:AlternateContent>"#));
    assert!(b.fallback);
    let b = select_branch(el(
        r#"<mc:AlternateContent><mc:Choice xmlns:x="urn:unknown" Requires="x"><p:sp/></mc:Choice></mc:AlternateContent>"#,
    ));
    assert!(b.node.is_none());
}

#[test]
fn placeholders() {
    let sp = |id: &str, ph: &str| {
        format!(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="{id}" name=""/><p:cNvSpPr/><p:nvPr><p:ph {ph}/></p:nvPr></p:nvSpPr><p:spPr/></p:sp>"#
        )
    };
    let layout = el(&format!(
        "<p:spTree >{}{}{}{}<p:grpSp><p:nvGrpSpPr/><p:grpSpPr/>{}</p:grpSp></p:spTree>",
        sp("2", r#"type="title""#),
        sp("3", r#"idx="1""#),
        sp("4", r#"sz="half" idx="2""#),
        sp("5", r#"type="dt" sz="half" idx="10""#),
        sp("6", r#"type="pic" idx="13""#),
    ));
    let master = el(&format!(
        "<p:spTree >{}{}{}</p:spTree>",
        sp("2", r#"type="title""#),
        sp("3", r#"type="body" idx="1""#),
        sp("4", r#"type="dt" sz="half" idx="2""#),
    ));
    let twins = el(&format!(
        "<p:spTree >{}{}{}{}{}</p:spTree>",
        sp("2", r#"type="body" idx="1""#),
        sp("3", r#"type="body" idx="1""#),
        sp("4", r#"type="body" idx="2""#),
        sp("5", r#"type="pic" idx="7""#),
        sp("6", r#"type="body" idx="7""#),
    ));
    for (tree, type_, idx, want) in [
        (layout, "title", "", "2"),
        (layout, "ctrTitle", "", "2"), // falls back to title
        (layout, "", "1", "3"),
        (layout, "", "2", "4"),
        (layout, "dt", "10", "5"),
        (layout, "pic", "13", "6"), // inside a group
        (master, "", "1", "3"),     // obj -> body
        (master, "subTitle", "1", "3"),
        (master, "dt", "10", "4"), // type wins over idx
        (master, "sldNum", "12", "none"),
        (twins, "body", "1", "2"), // the first of two alike
        (twins, "body", "2", "4"), // both before type alone
        (twins, "body", "", "2"),  // the first of the type
        (twins, "", "7", "5"),     // the type of the first of the idx
        (twins, "obj", "2", "4"),  // idx and second type
        (twins, "ftr", "7", "5"),  // idx alone
    ] {
        let r = PhRef {
            type_: type_.into(),
            idx: idx.into(),
            has_type: !type_.is_empty(),
        };
        let id = Placeholders::of(tree)
            .find(&r)
            .map_or("none".to_string(), |n| {
                attr_or_empty(n.elements()[0].elements()[0], "id")
            });
        assert_eq!(id, want, "{r:?}");
    }
    let none = Placeholders::default().find(&PhRef::default());
    assert!(none.is_none());
    let styles = ["ctrTitle", "obj", "ftr"].map(master_text_style);
    assert_eq!(styles, ["titleStyle", "bodyStyle", "otherStyle"]);
}

/// Every a:grpFill child shares its group's fill, whose XML can be large,
/// instead of holding a copy.
#[test]
fn group_fill_is_shared() {
    let chain = [Link {
        elem: Some(el("<p:spPr><a:grpFill/></p:spPr>")),
        origin: FROM_SLIDE.into(),
    }];
    let group = std::rc::Rc::new(Fill {
        type_: "gradFill".into(),
        ..Default::default()
    });
    let got = ColorCtx::default()
        .read_fill(&chain, None::<Node>, Some(&group), false, None)
        .unwrap();
    assert!(std::rc::Rc::ptr_eq(&got, &group));
}

/// An inherited body attribute is the document's own text, not a copy for
/// each object that inherits it.
#[test]
fn inherited_body_attr_is_borrowed() {
    let chain = [Link {
        elem: Some(el(
            r#"<p:sp><p:txBody><a:bodyPr vert="vert270"/></p:txBody></p:sp>"#,
        )),
        origin: FROM_SLIDE.into(),
    }];
    let value = |name| read_body_attr(&chain, name).unwrap().0;
    assert!(matches!(
        value("vert"),
        std::borrow::Cow::Borrowed("vert270")
    ));
    assert!(matches!(
        value("wrap"),
        std::borrow::Cow::Borrowed("square")
    ));
}
