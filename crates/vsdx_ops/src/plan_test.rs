use crate::*;

/// The code@path of each fault of a plan.
fn faults(text: &str) -> Vec<String> {
    parse_plan(text.as_bytes())
        .1
        .iter()
        .map(|e| format!("{}@{}", e.code, e.path))
        .collect()
}

/// A plan's faults are the code and path of the row, in op order.
#[test]
fn parse_plan_rows() {
    for (text, want) in [
        (r#"{"ops":[]}"#, "invalid_plan@ops"),
        (
            r#"{"units":"cm","ops":[{"op":"page.rename","at":"page0","name":"X"}]}"#,
            "invalid_plan@units",
        ),
        (
            r#"{"ops":[{"op":"object.add","at":"page0","geom":"rect","master":"master2","box":[0,0,10,10]}]}"#,
            "invalid_operation@ops[0].geom",
        ),
        (
            r#"{"ops":[{"op":"object.add","at":"page0","kind":"connector","to":[10,10]}]}"#,
            "invalid_operation@ops[0].from",
        ),
        (
            r#"{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[]}]}"#,
            "invalid_operation@ops[0].box",
        ),
        (
            r#"{"ops":[{"op":"object.add","at":"page0","geom":"rect","box":[0,0,10,10],"fill":{"hex":"red"}}]}"#,
            "invalid_operation@ops[0].fill.hex",
        ),
        (
            r#"{"ops":[{"op":"page.set","at":"page0"}]}"#,
            "invalid_operation@ops[0]",
        ),
        (
            r#"{"ops":[{"op":"page.set","at":"page0","orientation":"upright"},{"op":"page.set","at":"page0","size":[0,10]}]}"#,
            "invalid_operation@ops[0].orientation invalid_operation@ops[1].size",
        ),
        (
            r#"{"ops":[{"op":"text.set","at":"page0/s1","html":"<p><a href=\"x\">a</a></p>"},{"op":"text.set","at":"page0/s1","html":"<p bogus=\"1\">x</p>"}]}"#,
            "invalid_operation@ops[0].html<a> invalid_operation@ops[1].html@bogus",
        ),
        (
            r#"{"ops":[{"op":"prop.set","at":"$r/prop:Cost","value":2}]}"#,
            "",
        ),
        (
            r#"{"ops":[{"op":"object.add","at":"page0","kind":"connector","from_glue":"$p/s5:2","to":[10,10]}]}"#,
            "",
        ),
    ] {
        assert_eq!(faults(text).join(" "), want, "{text}");
    }
}

/// Fill "none" decodes to none alone.
#[test]
fn fill_none() {
    let (plan, _) = parse_plan(br#"{"ops":[{"op":"object.set","at":"page0/s1","fill":"none"}]}"#);
    let plan = plan.unwrap();
    let set = spec_as::<ObjectSetSpec>(&*plan.ops[0]).unwrap();
    assert_eq!(
        set.fill,
        Some(PaintSpec {
            none: true,
            ..PaintSpec::default()
        })
    );
}

/// An alias names itself when it is not defined, and keeps its suffix.
#[test]
fn alias_suffixes() {
    let aliases = [("r".to_string(), "page0/s1".to_string())].into();
    assert_eq!(
        resolve_alias("$r/prop:Cost", &aliases, "at").unwrap(),
        "page0/s1/prop:Cost"
    );
    let err = resolve_alias("$undefined/prop:X", &aliases, "at").unwrap_err();
    assert_eq!(
        cli::Error::from(err).message,
        "alias $undefined is not defined"
    );
}
