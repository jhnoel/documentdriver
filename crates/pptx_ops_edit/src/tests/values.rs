use super::*;

#[test]
fn attributes() {
    for (ctype, attr, v, why) in [
        ("a:CT_PresetGeometry2D", "prst", "roundRect", None),
        (
            "a:CT_PresetGeometry2D",
            "prst",
            "notAShape",
            Some("a:ST_ShapeType (want one of line, lineInv"),
        ),
        ("a:CT_PresetLineDashProperties", "val", "sysDash", None),
        (
            "a:CT_PresetLineDashProperties",
            "val",
            "foo",
            Some("a:ST_PresetLineDashVal"),
        ),
        ("a:CT_LineProperties", "cap", "rnd", None),
        (
            "a:CT_LineProperties",
            "cap",
            "round",
            Some("want one of rnd, sq, flat"),
        ),
        ("a:CT_LineProperties", "w", "20116800", None),
        (
            "a:CT_LineProperties",
            "w",
            "20116801",
            Some("from 0 to 20116800"),
        ),
        ("a:CT_LineProperties", "w", "-1", Some("from 0 to 20116800")),
        (
            "a:CT_LineEndProperties",
            "type",
            "foo",
            Some("a:ST_LineEndType"),
        ),
        (
            "a:CT_LineEndProperties",
            "w",
            "huge",
            Some("want one of sm, med, lg"),
        ),
        ("a:CT_LineEndProperties", "len", "lg", None),
        (
            "a:CT_SchemeColor",
            "val",
            "accent7",
            Some("a:ST_SchemeColorVal"),
        ),
        ("a:CT_SystemColor", "val", "windowText", None),
        (
            "a:CT_SystemColor",
            "val",
            "notASystemColour",
            Some("a:ST_SystemColorVal"),
        ),
        ("a:CT_SystemColor", "lastClr", "00FF00", None),
        ("a:CT_SystemColor", "lastClr", "00FF0", Some("hex")),
        ("a:CT_PresetColor", "val", "red", None),
        (
            "a:CT_PresetColor",
            "val",
            "reddish",
            Some("a:ST_PresetColorVal"),
        ),
        ("a:CT_SRgbColor", "val", "4472C4", None),
        ("a:CT_SRgbColor", "val", "4472C", Some("6 hex digits")),
        ("a:CT_HslColor", "hue", "21599999", None),
        (
            "a:CT_HslColor",
            "hue",
            "21600000",
            Some("from 0 to 21599999"),
        ),
        ("a:CT_HslColor", "sat", "-5", None),
        ("a:CT_HslColor", "sat", "50%", None),
        ("a:CT_HslColor", "sat", "x", Some("or want the pattern")),
        (
            "a:CT_PositiveFixedPercentage",
            "val",
            "100001",
            Some("from 0 to 100000"),
        ),
        ("a:CT_TextBodyProperties", "anchor", "ctr", None),
        (
            "a:CT_TextBodyProperties",
            "anchor",
            "middle",
            Some("want one of t, ctr, b, just, dist"),
        ),
        ("a:CT_TextBodyProperties", "wrap", "none", None),
        ("a:CT_TextBodyProperties", "lIns", "-91440", None),
        (
            "a:CT_TextBodyProperties",
            "lIns",
            "2147483648",
            Some("a:ST_Coordinate32"),
        ),
        (
            "a:CT_TextCharacterProperties",
            "sz",
            "99",
            Some("from 100 to 400000"),
        ),
        ("a:CT_Connection", "idx", "-1", Some("xsd:unsignedInt")),
    ] {
        match why {
            None => check_attr(ctype, attr, v).unwrap(),
            Some(why) => want_err(check_attr(ctype, attr, v), err_schema(), why),
        }
    }
    assert!(
        !check_attr("a:CT_LineProperties", "nope", "x")
            .unwrap_err()
            .is(&err_schema())
    );
}

#[test]
fn child_types() {
    for ct in [
        "a:CT_SRgbColor",
        "a:CT_SchemeColor",
        "a:CT_SystemColor",
        "a:CT_PresetColor",
        "a:CT_HslColor",
        "a:CT_ScRgbColor",
    ] {
        assert_eq!(
            child_type(ct, "a:lumMod").as_deref(),
            Some("a:CT_Percentage"),
            "{ct}"
        );
        assert_eq!(child_type(ct, "a:bogus"), None, "{ct}");
    }
    assert_eq!(attr_type("a:CT_InverseTransform", "val"), None);
}

#[test]
fn colours() {
    let modifier = |name: &str, val: &str| pptx_derive::Mod {
        name: name.into(),
        val: val.into(),
    };
    let colour = |kind: &str, val: &str, mods: Vec<pptx_derive::Mod>| pptx_derive::Color {
        kind: kind.into(),
        val: val.into(),
        mods,
        ..Default::default()
    };
    check_slide_color(&colour(
        "scheme",
        "accent1",
        vec![modifier("lumMod", "75000"), modifier("inv", "")],
    ))
    .unwrap();
    for (c, want) in [
        (
            colour("paint", "x", vec![]),
            "value outside the schema: colour kind \"paint\"",
        ),
        (
            colour("srgb", "00FF00", vec![modifier("lumMod", "")]),
            "value outside the schema: modifier lumMod needs a value",
        ),
        (
            colour("srgb", "00FF00", vec![modifier("inv", "1")]),
            "value outside the schema: modifier inv takes no value",
        ),
        (
            colour("scheme", "phClr", vec![]),
            &err_placeholder_color().to_string(),
        ),
    ] {
        assert_eq!(check_slide_color(&c).unwrap_err().to_string(), want);
    }
    want_err(
        check_color(&colour("srgb", "00FF00", vec![modifier("extLst", "1x")])),
        err_schema(),
        "",
    );
    want_err(
        check_color(&colour("srgb", "00FF00", vec![modifier("bogus", "1")])),
        err_schema(),
        "\"bogus\" is not a colour modifier (want one of tint, shade",
    );
}

#[test]
fn child_orders() {
    let slots = child_order("a:CT_TextParagraphProperties").unwrap();
    let bullets = slots
        .iter()
        .find(|s| s.first().is_some_and(|n| n == "a:buNone"))
        .unwrap();
    assert_eq!(bullets.join(","), "a:buNone,a:buAutoNum,a:buChar,a:buBlip");
    assert!(child_order("a:CT_Nothing").is_none());
}
