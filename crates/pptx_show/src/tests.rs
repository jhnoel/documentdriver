use crate::*;

/// Stored number text is shown as a JSON number only when it is one: a
/// modifier is quoted, an adjust value is its formula, and a body value is
/// left out otherwise.
#[test]
fn stored_numbers() {
    for (s, want) in [
        ("75000", "75000"),
        ("-5", "-5"),
        ("0", "0"),
        ("075000", "\"075000\""),
        ("-05", "\"-05\""),
        ("50%", "\"50%\""),
        ("+5", "\"+5\""),
        ("-", "\"\""),
    ] {
        assert_eq!(String::from_utf8(num(s)).unwrap(), want, "{s}");
    }
    for (fmla, want) in [
        ("val 25000", "{\"a\":25000}"),
        ("val -1.5e3", "{\"a\":-1.5e3}"),
        ("val Inf", "{\"a\":\"val Inf\"}"),
        ("val nan", "{\"a\":\"val nan\"}"),
        ("val 0x10p1", "{\"a\":\"val 0x10p1\"}"),
        ("val 007", "{\"a\":\"val 007\"}"),
        ("val +5", "{\"a\":\"val +5\"}"),
        ("val 50%", "{\"a\":\"val 50%\"}"),
    ] {
        let a = pptx_derive::Adjust {
            name: "a".into(),
            fmla: fmla.into(),
        };
        assert_eq!(adj(&[a]).as_str(), want);
    }
    for (key, v, want) in [
        ("numCol", "3", Some("3")),
        ("numCol", "007", None),
        ("numCol", "+3", None),
        ("numCol", "x", None),
        ("fontScale", "62.5%", Some("62.5")),
        ("fontScale", "+62.5%", Some("62.5")),
        ("fontScale", "62500", Some("62.5")),
        ("fontScale", "007%", None),
        ("fontScale", "Inf%", None),
        ("fontScale", "%", None),
        ("fontScale", "+-5%", None),
        ("lnSpcReduction", "20%", Some("20")),
        ("lnSpcReduction", "0x1p4%", None),
    ] {
        let got = body_value(key, v, &mut pptx_derive::format_num);
        assert_eq!(got.as_ref().map(|r| r.as_str()), want, "{key} {v}");
    }
}

/// A colour is a string when it is one hex value, an object with its
/// modifiers or its reference otherwise; a value outside its type is shown
/// as stored.
#[test]
fn colours() {
    let shown = |kind: &str, val: &str, mods: &[(&str, &str)], hex: &str| {
        let mods = mods.iter().map(|(n, v)| pptx_derive::Mod {
            name: n.to_string(),
            val: v.to_string(),
        });
        color(Some(&pptx_derive::ShownColor {
            color: pptx_derive::Color {
                kind: kind.into(),
                val: val.into(),
                mods: mods.collect(),
                ..Default::default()
            },
            hex: hex.into(),
            alpha: 1.0,
        }))
        .as_str()
        .to_string()
    };
    for (got, want) in [
        (shown("srgb", "FF0000", &[], "#FF0000"), r##""#FF0000""##),
        (
            shown(
                "srgb",
                "FF0000",
                &[("lumMod", "50000"), ("inv", "")],
                "#00FFFF",
            ),
            r##"{"hex":"#FF0000","mods":[{"lum_mod":50000},"inv"]}"##,
        ),
        (
            shown("scheme", "folHlink", &[], "#800080"),
            r##"{"scheme":"fol_hlink","hex":"#800080"}"##,
        ),
        (
            shown("prst", "dkBlue", &[], "#00008B"),
            r##"{"preset":"dk_blue","hex":"#00008B"}"##,
        ),
        (
            shown("sys", "windowText", &[], "#000000"),
            r##"{"sys":"window_text","hex":"#000000"}"##,
        ),
        (
            shown("scheme", "notAColour", &[], ""),
            r#"{"scheme":"notAColour"}"#,
        ),
    ] {
        assert_eq!(got, want);
    }
}

/// An end shows the size the file states, and none when it states none.
#[test]
fn line_ends() {
    for (typ, w, len, want) in [
        ("triangle", "", "", r#"{"arrow":"triangle"}"#),
        ("none", "", "", r#""none""#),
        ("none", "med", "med", r#""none""#),
        ("oval", "lg", "lg", r#"{"arrow":"oval","size":"large"}"#),
        (
            "oval",
            "sm",
            "lg",
            r#"{"arrow":"oval","size":{"width":"small","length":"large"}}"#,
        ),
        (
            "oval",
            "sm",
            "",
            r#"{"arrow":"oval","size":{"width":"small"}}"#,
        ),
        ("bow", "huge", "huge", r#"{"arrow":"bow","size":"huge"}"#),
    ] {
        let a = pptx_derive::Arrow {
            type_: typ.into(),
            w: w.into(),
            len: len.into(),
        };
        assert_eq!(arrow(&a).as_str(), want);
    }
}
