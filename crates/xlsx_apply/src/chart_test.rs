//! Row and column edits against the charts of a workbook.
use crate::laws_test::*;
use crate::testbook::{Book, Part, Sheet};
use laws::TempDir;

// A row edit refuses to move a range of a chart drawn on another sheet,
// writes nothing then, and goes ahead when the range stays.
#[test]
fn row_insert_and_chart_ranges() {
    let sheet = |name: &str, rows: &str| Sheet {
        name: name.into(),
        rows: rows.into(),
        ..Default::default()
    };
    let book = Book {
        sheets: vec![
            sheet("Data", r#"<row r="40"><c r="A40"><v>1</v></c></row>"#),
            sheet("Dash", ""),
        ],
        parts: vec![Part {
            name: "xl/charts/chart1.xml".into(),
            content_type: ooxml_ctypes::CT_DRAWINGML_CHART.into(),
            body: r#"<c:v xmlns:c="c"><c:f>Data!$A$20:$A$30</c:f></c:v>"#.into(),
        }],
        ..Default::default()
    };
    let dir = TempDir::new();
    let src = book.write(&dir, "in.xlsx").unwrap();
    let before = file_bytes(&src);
    let insert = |row: i64| {
        law_op(xlsx_ops::RowInsert {
            at: xlsx_ops::at_rows(&format!("Data!{row}:{row}")),
            position: xlsx_ops::Position(xlsx_ops::BEFORE.into()),
            ..Default::default()
        })
    };
    let err = refusal(&law_apply(&src, &src, &[insert(15)]).unwrap_err()).unwrap();
    assert_eq!(
        err.detail,
        "the chart range Data!$A$20:$A$30 (/xl/charts/chart1.xml)"
    );
    assert!(file_bytes(&src) == before);
    law_apply(&src, &src, &[insert(31)]).unwrap();
    assert!(file_bytes(&src) != before, "row 40 moves");
}

// A chart part that does not parse, named or not, does not stop a row edit.
#[test]
fn row_insert_and_an_unreadable_chart() {
    for body in [
        r#"<c:v xmlns:c="c"><c:f>Data!$A$20</c:f>"#,
        r#"<c:v xmlns:c="c">&amp;</c:w>"#,
    ] {
        let book = Book {
            sheets: vec![Sheet {
                name: "Data".into(),
                rows: r#"<row r="20"><c r="A20"><v>1</v></c></row>"#.into(),
                ..Default::default()
            }],
            parts: vec![Part {
                name: "xl/charts/chart1.xml".into(),
                content_type: ooxml_ctypes::CT_DRAWINGML_CHART.into(),
                body: body.into(),
            }],
            ..Default::default()
        };
        let dir = TempDir::new();
        let src = book.write(&dir, "in.xlsx").unwrap();
        let insert = law_op(xlsx_ops::RowInsert {
            at: xlsx_ops::at_rows("Data!15:15"),
            position: xlsx_ops::Position(xlsx_ops::BEFORE.into()),
            ..Default::default()
        });
        law_apply(&src, &src, &[insert]).unwrap();
    }
}

// A workbook that types no part is edited as one without charts.
#[test]
fn row_insert_without_content_types() {
    const REL: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";
    const MAIN: &str = "http://schemas.openxmlformats.org/spreadsheetml/2006/main";
    let rels = |kind: &str, target: &str| {
        format!(
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="{REL}/{kind}" Target="{target}"/></Relationships>"#
        )
    };
    let members = [
        ("_rels/.rels", rels("officeDocument", "xl/workbook.xml")),
        (
            "xl/_rels/workbook.xml.rels",
            rels("worksheet", "worksheets/sheet1.xml"),
        ),
        (
            "xl/workbook.xml",
            format!(
                r#"<workbook xmlns="{MAIN}" xmlns:r="{REL}"><sheets><sheet name="Data" sheetId="1" r:id="rId1"/></sheets></workbook>"#
            ),
        ),
        (
            "xl/worksheets/sheet1.xml",
            format!(
                r#"<worksheet xmlns="{MAIN}"><sheetData><row r="20"><c r="A20"><v>1</v></c></row></sheetData></worksheet>"#
            ),
        ),
    ];
    let data = opc::build_zip_of(members.iter().map(|(n, b)| (*n, b.as_bytes()))).unwrap();
    let dir = TempDir::new();
    let src = dir.path().join("in.xlsx").to_string_lossy().into_owned();
    std::fs::write(&src, data).unwrap();
    let op = law_op(xlsx_ops::RowInsert {
        at: xlsx_ops::at_rows("Data!15:15"),
        position: xlsx_ops::Position(xlsx_ops::BEFORE.into()),
        ..Default::default()
    });
    law_apply(&src, &src, &[op]).unwrap();
}
