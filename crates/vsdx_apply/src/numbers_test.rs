//! Numbers at their edges: a weight in the plan's units, a page size
//! that is 0 when stored, a dash.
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
