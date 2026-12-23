//! What find says of a match holds for text.replace.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::TempDir;
use std::collections::BTreeSet;
use xlsx_ops::{TextReplace, at_text};

/// book has a cell of every kind that find matches: shared and inline
/// strings, plain and with runs, a table with its header, numbers and other
/// values, and formulas with an array.
fn book() -> Book {
    let mut book = v2_book();
    let strings = book.sst.get_or_insert_default();
    strings.push("<t>plain</t>".into());
    strings.push("<r><t>two </t></r><r><t>runs</t></r>".into());
    let rows = r#"<row r="1"><c r="A1" t="s"><v>3</v></c><c r="B1" t="s"><v>4</v></c><c r="C1" t="inlineStr"><is><t>inline</t></is></c><c r="D1" t="inlineStr"><is><r><t>in </t></r><r><t>runs</t></r></is></c><c r="F1" t="s"><v>3</v></c></row><row r="2"><c r="A2"><v>12.5</v></c><c r="B2" t="b"><v>1</v></c><c r="C2" t="e"><v>#N/A</v></c><c r="D2" t="str"><f>UPPER("x")</f><v>X</v></c><c r="E2" t="str"><v>stored</v></c><c r="F2" t="s"><v>3</v></c></row><row r="3"><c r="A3" t="str"><f t="array" ref="A3:B3">{"a","b"}</f><v>a</v></c><c r="B3" t="inlineStr"><is><t>b</t></is></c></row>"#;
    book.sheets.push(Sheet {
        name: "Kinds".into(),
        rows: rows.into(),
        ..Sheet::default()
    });
    book
}

/// Every match without not_replaceable is replaced by a text.replace of its
/// text at its cell, and every one with it is refused.
#[test]
fn not_replaceable_is_what_text_replace_refuses() {
    let dir = TempDir::new();
    let (plain, src) = (
        book().write(&dir, "plain.xlsx").unwrap(),
        dir.file("in.xlsx"),
    );
    let (plan, _) =
        xlsx_ops::parse_plan(br#"{"ops":[{"op":"table.add","at":"Kinds!F1:F2","name":"T"}]}"#);
    let options = crate::Options {
        out: src.clone(),
        ..Default::default()
    };
    crate::run(&plain, &mut plan.unwrap(), &options).unwrap();
    let request = xlsx_read::FindRequest {
        view: xlsx_model::VIEW_VALUES,
        ..Default::default()
    };
    let data = std::fs::read(&src).unwrap();
    let found = xlsx_read::find(&data, &request, &Default::default()).unwrap();
    let mut seen = BTreeSet::new();
    for m in &found.matches {
        let op = law_op(TextReplace {
            at: at_text(&m.at),
            select: m.text.clone(),
            with: "changed".into(),
            ..TextReplace::default()
        });
        let ran = law_run(&src, &dir.file("out.xlsx"), &[op]);
        assert_eq!(ran.is_ok(), m.not_replaceable.is_empty(), "{m:?}");
        seen.insert(m.not_replaceable);
    }
    let rows = plan::NOT_REPLACEABLE.iter();
    let mut want: BTreeSet<&str> = rows
        .filter(|r| r.formats.contains(&"xlsx"))
        .map(|r| r.why)
        .collect();
    want.insert("");
    assert_eq!(seen, want);
}
