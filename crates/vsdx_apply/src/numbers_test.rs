//! Numbers at their edges: a weight in the plan's units.
use crate::testdrawing::fixture;
use crate::*;

/// applied is the JSON of page0 after plan ran on the fixture name.
fn applied(name: &str, plan: &str) -> String {
    let (parsed, errs) = vsdx_ops::parse_plan(plan.as_bytes());
    assert!(errs.is_empty(), "{plan}: {errs:?}");
    let d = fixture(name);
    let out = d.dir.file("out.vsdx");
    let options = Options {
        out: out.clone(),
        ..Default::default()
    };
    run(&d.path, parsed.as_ref(), &options).unwrap_or_else(|e| panic!("{plan}: {e}"));
    read_page(&std::fs::read(out).unwrap())
}

/// read_page is the JSON of page0 of a drawing.
fn read_page(data: &[u8]) -> String {
    let json = vsdx_read::page(data, "sha256:x", "page0", &Default::default());
    String::from_utf8(json.unwrap_or_else(|e| panic!("page0: {e}"))).unwrap()
}

/// A new connector's line weight is in the plan's units, as a shape's is.
#[test]
fn connector_line_in_the_units_of_the_plan() {
    for plan in [
        r#"{"units":"in","ops":[{"op":"object.add","at":"page0","kind":"connector","from":[1,1],"to":[3,3],"line":{"w":0.1}}]}"#,
        r#"{"units":"in","ops":[{"op":"object.add","at":"page0","geom":"rect","box":[1,1,2,2],"line":{"w":0.1}}]}"#,
        r#"{"ops":[{"op":"object.add","at":"page0","kind":"connector","from":[72,72],"to":[216,216],"line":{"w":7.2}}]}"#,
    ] {
        let page = applied("v1-minimal", plan);
        assert!(page.contains(r#""line":{"w":7.2,"#), "{plan}: {page}");
    }
}
