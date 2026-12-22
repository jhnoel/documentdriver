//! Edits of workbooks with defects: what the input holds is refused at the
//! operation, or left as it is, and never written wrong.
use crate::testbook::{Book, Sheet, parts};
use crate::*;
use laws::TempDir;
use xlsx_ops::*;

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
