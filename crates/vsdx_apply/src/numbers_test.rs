//! Numbers at their edges: a weight in the plan's units, a page size
//! that is 0 when stored, a dash, values no view can show.
use crate::testdrawing::{fixture, patched};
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

/// refusal is the error of plan on the fixture name, whose output is not
/// written.
fn refusal(name: &str, plan: &str) -> cli::Error {
    let (parsed, errs) = vsdx_ops::parse_plan(plan.as_bytes());
    assert!(errs.is_empty(), "{plan}: {errs:?}");
    let d = fixture(name);
    let out = d.dir.file("out.vsdx");
    let options = Options {
        out: out.clone(),
        ..Default::default()
    };
    let Err(e) = run(&d.path, parsed.as_ref(), &options) else {
        panic!("{plan} applied")
    };
    assert!(
        !std::path::Path::new(&out).exists(),
        "{plan} wrote its output"
    );
    e.with_as::<cli::Error, _>(cli::Error::clone)
        .expect("a contract error")
}

/// read_page is the JSON of page0 of a drawing.
pub(crate) fn read_page(data: &[u8]) -> String {
    let json = vsdx_read::page(data, "sha256:x", "page0", &Default::default());
    String::from_utf8(json.unwrap_or_else(|e| panic!("page0: {e}"))).unwrap()
}

/// A new connector's line weight is in the plan's units, as a shape's is.
#[test]
fn connector_line_in_the_units_of_the_plan() {
    for plan in [
        r#"{"units":"in","ops":[{"op":"object.add","at":"page0","kind":"connector","from":[1,1],"to":[3,3],"line":{"width":0.1}}]}"#,
        r#"{"units":"in","ops":[{"op":"object.add","at":"page0","geom":"rect","box":[1,1,2,2],"line":{"width":0.1}}]}"#,
        r#"{"ops":[{"op":"object.add","at":"page0","kind":"connector","from":[72,72],"to":[216,216],"line":{"width":7.2}}]}"#,
    ] {
        let page = applied("v1-minimal", plan);
        assert!(page.contains(r#""line":{"width":7.2,"#), "{plan}: {page}");
    }
}

/// A page size that is positive in points and 0 in inches is refused as a
/// size that is not positive.
#[test]
fn page_size_of_no_inches() {
    for op in [
        r#""op":"page.set","at":"page0""#,
        r#""op":"page.add","name":"q""#,
    ] {
        for size in ["[1e-323,34]", "[34,1e-323]"] {
            let plan = format!(r#"{{"ops":[{{{op},"size":{size}}}]}}"#);
            let e = refusal("v1-minimal", &plan);
            assert_eq!(
                (&*e.code, &*e.path, &*e.message),
                (
                    cli::CODE_INVALID_OPERATION,
                    "ops[0].size",
                    "size must be two positive numbers"
                ),
                "{plan}"
            );
        }
    }
}

/// line.dash is a LinePattern number, as a number or the string read
/// shows: each reads back as sent, and other text is refused before the
/// drawing is opened.
#[test]
fn dash_numbers() {
    let plan = |dash: &str| {
        format!(r#"{{"ops":[{{"op":"object.set","at":"page0/s1","line":{{"dash":{dash}}}}}]}}"#)
    };
    for dash in [
        "2", "\"2\"", "\"23\"", "\"254\"", "\"-1\"", "\"2.5\"", "\"1E+2\"", "1e2",
    ] {
        let page = applied("v1-minimal", &plan(dash));
        let want = format!(r#""dash":"{}"}}"#, dash.trim_matches('"'));
        assert!(page.contains(&want), "{dash}: {page}");
    }
    for (dash, shown) in [
        (r#""zz""#, r#""zz""#),
        (r#""""#, r#""""#),
        (r#""2 ""#, r#""2 ""#),
        (r#""Themed""#, r#""Themed""#),
        ("1e999", r#""1e999""#),
    ] {
        let (_, errs) = vsdx_ops::parse_plan(plan(dash).as_bytes());
        let got: Vec<_> = errs
            .iter()
            .map(|e| (&*e.code, &*e.path, &*e.message))
            .collect();
        let want = format!("dash {shown}: want a LinePattern number");
        assert_eq!(
            got,
            [(cli::CODE_INVALID_OPERATION, "ops[0].line.dash", &*want)],
            "{dash}"
        );
    }
}

/// A stored value that is finite, and not in percent or in points, is not
/// derived: the page reads without it, in JSON and drawn.
#[test]
fn values_that_are_not_finite_when_shown() {
    const PAGE: &str = "visio/pages/page1.xml";
    let read = |cells: &str| {
        let shape = format!(
            "<Shape ID='90' Type='Shape'><Cell N='PinX' V='1'/><Cell N='PinY' V='1'/><Cell N='Width' V='1'/><Cell N='Height' V='1'/><Cell N='LocPinX' V='0.5'/><Cell N='LocPinY' V='0.5'/><Cell N='Angle' V='0'/><Cell N='FlipX' V='0'/><Cell N='FlipY' V='0'/><Cell N='LinePattern' V='1'/><Cell N='ShdwPattern' V='1'/><Cell N='ShdwForegnd' V='#112233'/><Cell N='TextBkgnd' V='#112233'/>{cells}<Text>abc def</Text></Shape></Shapes>"
        );
        let d = patched("v1-minimal", &[(PAGE, "</Shapes>", &shape)]);
        let data = std::fs::read(&d.path).unwrap();
        let mut svg = Vec::new();
        vsdx_read::write_page_svg(&mut svg, &data, "sha256:x", "page0", &Default::default())
            .unwrap_or_else(|e| panic!("{cells}: {e}"));
        (read_page(&data), String::from_utf8(svg).unwrap())
    };
    for (cells, lacks) in [
        ("<Cell N='ShdwForegndTrans' V='1E+307'/>", "transparency"),
        ("<Cell N='TextBkgndTrans' V='1E+307'/>", "background\":"),
        ("<Cell N='LeftMargin' V='1E+307'/>", "insets\":"),
        ("<Cell N='TxtPinX' V='1E+308'/>", "never"),
        (
            "<Section N='Character'><Row IX='0'><Cell N='Size' V='1E+307'/></Row></Section>",
            "font-size",
        ),
        (
            "<Section N='Paragraph'><Row IX='0'><Cell N='SpLine' V='-1E+307'/><Cell N='IndLeft' V='1E+307'/></Row></Section>",
            "style=",
        ),
        (
            "<Section N='Paragraph'><Row IX='0'><Cell N='SpLine' V='-1E+306'/></Row></Section><Section N='Character'><Row IX='0'><Cell N='Size' V='100'/></Row></Section>",
            "never",
        ),
        (
            "<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='0'/><Cell N='Y' V='0'/></Row><Row T='LineTo' IX='2'><Cell N='X' V='1E+307'/><Cell N='Y' V='1'/></Row></Section>",
            "never",
        ),
    ] {
        let (page, svg) = read(cells);
        for text in [&page, &svg] {
            assert!(
                !text.contains("Inf") && !text.contains("NaN"),
                "{cells}: {text}"
            );
        }
        assert!(!page.contains(lacks), "{cells} shows {lacks}: {page}");
    }
}
