//! Edits of workbooks with defects: what the input holds is refused at the
//! operation, or left as it is, and never written wrong.
use crate::laws_test::refusal;
use crate::testbook::{Book, Sheet, parts};
use crate::*;
use laws::TempDir;
use xlsx_ops::*;

const ROW1: &str = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;

/// dry applies spec to the workbook data without writing.
fn dry(data: &[u8], spec: Box<dyn Spec>) -> gostd::Result<ApplyResult> {
    let dir = TempDir::new();
    let path = dir.file("in.xlsx");
    std::fs::write(&path, data)?;
    run(
        &path,
        &mut new_plan(vec![spec]),
        &Options {
            dry_run: true,
            ..Default::default()
        },
    )
}

/// refused is the contract error spec fails with on b.
fn refused(b: &Book, spec: Box<dyn Spec>) -> cli::Error {
    let Err(err) = dry(&b.bytes().unwrap(), spec) else {
        panic!("want a refusal");
    };
    refusal(&err).unwrap_or_else(|| panic!("got {err}, want a refusal"))
}

/// rezip is b's package with every old of the part name replaced by new.
fn rezip(b: &Book, name: &str, old: &str, new: &str) -> Vec<u8> {
    let mut members = parts(&b.bytes().unwrap()).unwrap();
    let part = members.get_mut(name).unwrap();
    let text = std::str::from_utf8(part).unwrap();
    assert!(text.contains(old), "no {old} in {name}");
    *part = text.replacen(old, new, 1).into_bytes();
    opc::build_zip_of(members.iter().map(|(n, b)| (n.as_str(), b.as_slice()))).unwrap()
}

/// one is a workbook of the one sheet S.
fn one(s: Sheet) -> Book {
    Book {
        sheets: vec![Sheet {
            name: "S".into(),
            ..s
        }],
        ..Default::default()
    }
}

/// Formatting columns of a sheet whose col runs overlap or do not parse is
/// unreadable_target, as inserting one is.
#[test]
fn column_runs_unreadable() {
    for cols in [
        r#"<cols><col min="1" max="3" width="9"/><col min="2" max="5" width="12"/></cols>"#,
        r#"<cols><col width="3"/></cols>"#,
    ] {
        let b = one(Sheet {
            head: cols.into(),
            rows: ROW1.into(),
            ..Default::default()
        });
        let want = refused(
            &b,
            Box::new(ColumnInsert {
                at: at_cols("S!B:B"),
                position: Position(BEFORE.into()),
                ..Default::default()
            }),
        );
        let specs: [Box<dyn Spec>; 2] = [
            Box::new(ColumnFormat {
                at: at_cols("S!B:B"),
                width: Some(20.0),
                ..Default::default()
            }),
            Box::new(RangeFormat {
                at: at_range("S!A:C"),
                bold: Some(true),
                ..Default::default()
            }),
        ];
        for spec in specs {
            let e = refused(&b, spec);
            assert_eq!(
                (e.code.as_str(), e.path.as_str(), &e.message, &e.detail),
                (
                    cli::CODE_UNREADABLE_TARGET,
                    "ops[0].at",
                    &want.message,
                    &want.detail
                ),
                "{cols}"
            );
        }
    }
}

/// An insert that would number a page break past what the format holds is
/// refused; the part of a shared formula group that no index is left for is
/// written as plain formulas.
#[test]
fn shifted_numbers_stay_in_range() {
    const LAST: i64 = i64::MAX;
    let insert = || {
        Box::new(RowInsert {
            at: at_rows("S!3:3"),
            position: Position(BEFORE.into()),
            ..Default::default()
        })
    };
    let b = one(Sheet {
        rows: ROW1.into(),
        end: format!(
            r#"<rowBreaks count="1" manualBreakCount="1"><brk id="{LAST}" man="1"/></rowBreaks>"#
        ),
        ..Default::default()
    });
    let e = refused(&b, insert());
    assert_eq!(
        (e.code.as_str(), e.path.as_str()),
        (cli::CODE_OPERATION_FAILED, "ops[0].at"),
        "{}",
        e.detail
    );
    for si in [i64::from(u32::MAX), LAST] {
        let child =
            |r: i64| format!(r#"<row r="{r}"><c r="A{r}"><f t="shared" si="{si}"/></c></row>"#);
        let mut b = one(Sheet {
            rows: format!(
                r#"<row r="1"><c r="A1"><f t="shared" ref="A1:A4" si="{si}">O!A1</f></c></row>{}{}{}"#,
                child(2),
                child(3),
                child(4)
            ),
            ..Default::default()
        });
        b.sheets.push(Sheet {
            name: "O".into(),
            ..Default::default()
        });
        let dir = TempDir::new();
        let (src, dst) = (dir.file("in.xlsx"), dir.file("out.xlsx"));
        std::fs::write(&src, b.bytes().unwrap()).unwrap();
        let options = Options {
            out: dst.clone(),
            ..Default::default()
        };
        run(&src, &mut new_plan(vec![insert()]), &options).unwrap();
        let out = parts(&std::fs::read(&dst).unwrap()).unwrap();
        let text = std::str::from_utf8(&out["xl/worksheets/sheet1.xml"]).unwrap();
        for want in [
            format!(r#"ref="A1:A2" si="{si}">O!A1</f>"#),
            r#"<c r="A4"><f>O!A3</f>"#.into(),
            r#"<c r="A5"><f>O!A4</f>"#.into(),
        ] {
            assert!(text.contains(&want), "si {si}: no {want} in {text}");
        }
    }
}

/// An element of another namespace among a workbook's sheets or names is
/// neither: sheet.rename renames the sheet it is given, sheet.delete leaves
/// the other element as it is.
#[test]
fn foreign_workbook_entries() {
    const SHEET: &str = r#"<q:sheet xmlns:q="urn:q" name="F"/>"#;
    const NAME: &str =
        r#"<q:definedName xmlns:q="urn:q" name="Z" localSheetId="0">x</q:definedName>"#;
    let b = Book {
        sheets: ["One", "Two", "Three"]
            .map(|name| Sheet {
                name: name.into(),
                ..Default::default()
            })
            .into(),
        defined_names: format!(r#"{NAME}<definedName name="N">Two!A1</definedName>"#),
        ..Default::default()
    };
    let data = rezip(
        &b,
        "xl/workbook.xml",
        "<sheets>",
        &format!("<sheets>{SHEET}"),
    );
    let cases: [(Box<dyn Spec>, &[&str]); 2] = [
        (
            Box::new(SheetRename {
                at: at_sheet("sheet:Two"),
                name: "New".into(),
            }),
            &[
                r#"name="One""#,
                r#"name="New" sheetId="2""#,
                r#"name="Three""#,
                ">New!A1<",
            ],
        ),
        (
            Box::new(SheetDelete {
                at: at_sheet("sheet:One"),
            }),
            &[r#"name="Two""#, r#"name="Three""#, ">Two!A1<"],
        ),
    ];
    for (spec, want) in cases {
        let out = dry(&data, spec).unwrap().output;
        let got = String::from_utf8(parts(&out).unwrap().remove("xl/workbook.xml").unwrap());
        let got = got.unwrap();
        for w in [SHEET, NAME].iter().chain(want) {
            assert!(got.contains(w), "no {w} in {got}");
        }
    }
}

/// A sheet whose root declares, in single quotes, a namespace with a double
/// quote in its name is edited as any.
#[test]
fn single_quoted_namespace() {
    let b = one(Sheet {
        rows: r#"<row r="1"><c r="A1" t="inlineStr"><is><t>foo</t></is></c></row>"#.into(),
        tail: r#"<hyperlinks><hyperlink ref="B1" location="S!A1"/></hyperlinks>"#.into(),
        ..Default::default()
    });
    let data = rezip(
        &b,
        "xl/worksheets/sheet1.xml",
        "<worksheet ",
        r#"<worksheet xmlns:q='urn:a"b' "#,
    );
    let specs: [Box<dyn Spec>; 4] = [
        Box::new(ColumnFormat {
            at: at_cols("S!B:B"),
            width: Some(20.0),
            ..Default::default()
        }),
        Box::new(TextReplace {
            at: at_text("sheet:S"),
            select: "foo".into(),
            with: "bar".into(),
            all: true,
            ..Default::default()
        }),
        Box::new(SheetRename {
            at: at_sheet("sheet:S"),
            name: "New".into(),
        }),
        Box::new(RangeSetHyperlink {
            at: at_range("S!A1"),
            url: Some("https://example.com/".into()),
            ..Default::default()
        }),
    ];
    for (i, spec) in specs.into_iter().enumerate() {
        if let Err(e) = dry(&data, spec) {
            panic!("operation {i}: {e}");
        }
    }
}
