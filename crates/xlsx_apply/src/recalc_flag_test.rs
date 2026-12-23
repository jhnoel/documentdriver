//! With --recalc the workbook asks to be recalculated on open only when a
//! formula was left without a value. A script stands in for LibreOffice: it
//! answers with a workbook the test made.
use crate::laws_test::*;
use crate::testbook::Book;
use crate::*;
use laws::TempDir;
use std::rc::Rc;

/// recalculated sets Budget!B2 of book to the number value (what it holds is
/// 10) with a LibreOffice that answers with book after change; it returns the
/// result and the workbook part written.
fn recalculated(book: &Book, value: &str, change: impl Fn(&mut Book)) -> (ApplyResult, String) {
    let dir = TempDir::new();
    let src = book.write(&dir, "in.xlsx").unwrap();
    let mut answer = book.clone();
    change(&mut answer);
    let answer = answer.write(&dir, "answer.xlsx").unwrap();
    let bin = dir.file("soffice");
    // The arguments: ... --outdir <directory> <workbook>.
    let script = format!(
        "#!/bin/sh\nwhile [ $# -gt 2 ]; do shift; done\ncp '{answer}' \"$1/workbook.xlsx\"\n"
    );
    std::fs::write(&bin, script).unwrap();
    std::fs::set_permissions(&bin, std::os::unix::fs::PermissionsExt::from_mode(0o700)).unwrap();
    let json = format!(r#"{{"ops":[{{"op":"cell.set","at":"Budget!B2","value":{value}}}]}}"#);
    let (plan, errs) = xlsx_ops::parse_plan(json.as_bytes());
    assert!(errs.is_empty(), "{errs:?}");
    let dst = dir.file("out.xlsx");
    let options = Options {
        out: dst.clone(),
        recalc: Some(Rc::new(RecalcOptions {
            soffice: bin,
            ..Default::default()
        })),
        ..Default::default()
    };
    let res = run(&src, &mut plan.unwrap(), &options).unwrap();
    let parts = laws::parts(&dst).unwrap();
    let text = String::from_utf8(parts["/xl/workbook.xml"].clone()).unwrap();
    (res, text)
}

/// stale is whether res warns of stale values.
fn stale(res: &ApplyResult) -> bool {
    show_json(&res.hazards).contains("stale_values")
}

/// Every formula has its value: the flag the plan would set is not there, nor
/// the warning, and a workbook part that is as it was is not listed.
#[test]
fn a_complete_recalculation_asks_for_none() {
    let (res, text) = recalculated(&v2_book(), "11", |b| {
        b.sheets[0].rows = b.sheets[0].rows.replace("<v>30</v>", "<v>31</v>");
    });
    assert!(!text.contains("fullCalcOnLoad"), "{text}");
    assert!(text.contains(r#"<calcPr calcId="191029"/>"#), "{text}");
    assert!(!stale(&res));
    assert!(
        !res.parts.iter().any(|p| p == "/xl/workbook.xml"),
        "{:?}",
        res.parts
    );

    // One the input had goes too, with a calcPr that held nothing else.
    let mut book = v2_book();
    book.calc_pr = r#"<calcPr fullCalcOnLoad="1"/>"#.into();
    let (res, text) = recalculated(&book, "11", |_| ());
    assert!(!text.contains("calcPr"), "{text}");
    assert!(!stale(&res));
    assert!(res.parts.iter().any(|p| p == "/xl/workbook.xml"));
}

/// A formula LibreOffice does not know, one it left out, and an array
/// formula, whose other cells are not written, keep the flag.
#[test]
fn an_incomplete_recalculation_asks_excel() {
    let unknown = |b: &mut Book| {
        let rows = &b.sheets[1].rows;
        b.sheets[1].rows = rows.replace(
            r#"<c r="A1"><f>Budget!B2+1</f><v>11</v>"#,
            r##"<c r="A1" t="e"><f>Budget!B2+1</f><v>#NAME?</v>"##,
        );
    };
    let missing = |b: &mut Book| {
        b.sheets[0].rows = b.sheets[0].rows.replace("<v>30</v>", "");
    };
    let mut array = v2_book();
    let rows = &array.sheets[1].rows;
    array.sheets[1].rows = rows.replace(
        "<f>Budget!B2+1</f>",
        r#"<f t="array" ref="A1:B1">Budget!B2+1</f>"#,
    );
    for (name, (res, text)) in [
        ("unknown", recalculated(&v2_book(), "11", unknown)),
        ("missing", recalculated(&v2_book(), "11", missing)),
        ("array", recalculated(&array, "11", |_| ())),
    ] {
        assert!(text.contains(r#"fullCalcOnLoad="1""#), "{name}: {text}");
        assert!(stale(&res), "{name}");
    }
}
