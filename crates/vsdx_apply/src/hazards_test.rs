//! The reasons of a connector end that is not where its glue puts it, and
//! the hazards read shows of a whole drawing.
use crate::testdrawing::patched;
use crate::*;

const PAGE: &str = "visio/pages/page1.xml";
const GLUE: &str = "ToSheet='1' ToCell='Connections.X1'";

/// hazards_of applies ops to v5-glue with edits, and returns the hazards on
/// the connector s5 as reason and detail, and the file written.
fn hazards_of(edits: &[(&str, &str)], ops: &str) -> (Vec<(String, String)>, Vec<u8>) {
    let edits: Vec<_> = edits.iter().map(|(old, new)| (PAGE, *old, *new)).collect();
    let d = patched("v5-glue", &edits);
    let (plan, errs) = vsdx_ops::parse_plan(format!("{{\"ops\":[{ops}]}}").as_bytes());
    assert!(errs.is_empty(), "{ops}");
    let opt = Options {
        out: d.dir.file("out.vsdx"),
        ..Default::default()
    };
    let r = run(&d.path, plan.as_ref(), &opt).unwrap();
    let on_s5 = r.hazards.into_iter().filter(|h| h.at == "page0/s5");
    let shown = on_s5
        .inspect(|h| assert_eq!(h.kind, "stale_connector"))
        .map(|h| (h.reason, h.detail))
        .collect();
    (shown, std::fs::read(&opt.out).unwrap())
}

/// Each reason, on the end the plan left behind; one that is back at its
/// glue, glued no more or deleted is not reported.
#[test]
fn left_ends() {
    const MOVE: &str = r#"{"op":"object.move","at":"page0/s1","dx":30,"dy":5}"#;
    let route = (
        "<Row T='LineTo' IX='2'><Cell N='X' V='1' F='Width'/><Cell N='Y' V='0'/></Row>",
        "<Row T='LineTo' IX='2'><Cell N='X' V='0.5'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='3'><Cell N='X' V='1' F='Width'/><Cell N='Y' V='0'/></Row>",
    );
    let formula = (
        "<Cell N='BeginX' V='3'/>",
        "<Cell N='BeginX' V='3' F='ThePage!Foo'/>",
    );
    let cell = (GLUE, "ToSheet='1' ToCell='Geometry1.X2'");
    let chain = (GLUE, "ToSheet='3' ToCell='Connections.X1'");
    let whole = (GLUE, "ToSheet='1' ToCell='PinX'");
    let far = r#"{"op":"object.move","at":"page0/s1","dx":300,"dy":0}"#;
    let near = r#"{"op":"object.move","at":"page0/s1","dx":72,"dy":72}"#;
    let to_s3 = r#"{"op":"object.move","at":"page0/s2","dx":30,"dy":5}"#;
    let left = "from end was left where it was";
    let delete = format!(r#"{MOVE},{{"op":"object.delete","at":"page0/s5"}}"#);
    let free = format!(r#"{MOVE},{{"op":"object.set","at":"page0/s5","from_glue":"none"}}"#);
    for (edit, ops, want) in [
        (
            route,
            MOVE,
            Some(("route_geometry", "from end is 67.27 pt from site s1:1")),
        ),
        (
            formula,
            MOVE,
            Some((
                "formula_not_evaluated",
                "from end is 67.27 pt from site s1:1",
            )),
        ),
        (cell, MOVE, Some(("site_not_derived", left))),
        (chain, to_s3, Some(("target_moved", left))),
        (
            whole,
            far,
            Some(("whole_shape_glue", "from end is 199.45 pt outside shape s1")),
        ),
        (whole, near, None),
        (cell, &delete, None),
        (cell, &free, None),
        ((GLUE, GLUE), MOVE, None),
    ] {
        let (got, _) = hazards_of(&[edit], ops);
        let got: Vec<_> = got.iter().map(|(r, d)| (r.as_str(), d.as_str())).collect();
        assert_eq!(got, Vec::from_iter(want), "{edit:?} {ops}");
    }
}

/// An end a plan places away from its site is off it.
#[test]
fn placed_off_site() {
    let (got, _) = hazards_of(
        &[],
        r#"{"op":"object.set","at":"page0/s5","from_glue":"s2:1","from":[10,10]}"#,
    );
    assert_eq!(got[0].0, "off_site");
}

/// The list of pages has the hazard of a drawing Visio is to recalculate.
#[test]
fn stale_values_on_read() {
    let summary = |data: &[u8]| {
        let sum = vsdx_read::document(data, "").unwrap();
        String::from_utf8(cli::marshal(&sum.hazards).unwrap()).unwrap()
    };
    let (_, out) = hazards_of(&[], r#"{"op":"object.move","at":"page0/s1","dx":1,"dy":0}"#);
    assert_eq!(
        summary(&out),
        r#"[{"kind":"stale_values","at":"document","detail":"the drawing asks Visio to recalculate it on opening"}]"#
    );
    let input = patched("v5-glue", &[]);
    assert_eq!(summary(&std::fs::read(&input.path).unwrap()), "[]");
}
