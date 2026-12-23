//! Structural edits and the shared formulas of the other sheets.
use crate::testbook::{Book, Sheet, parts};
use crate::*;
use laws::TempDir;
use xlsx_ops::{BEFORE, Position, RowInsert, Spec, at_rows};

// row.insert between the cells a shared group on another sheet reads
// writes each member as a plain formula, keeping the <f>'s other
// attributes; an insert before all of them keeps the group.
#[test]
fn shared_on_other_sheet() {
    let sheet = |name: &str, rows: &str| Sheet {
        name: name.into(),
        rows: rows.into(),
        ..Default::default()
    };
    let book = Book {
        sheets: vec![
            sheet(
                "Data",
                r#"<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row>"#,
            ),
            sheet(
                "Use",
                r#"<row r="1"><c r="A1"><f t="shared" ca="1" ref="A1:A2" si="0">Data!A1</f><v>1</v></c></row><row r="2"><c r="A2"><f t="shared" si="0"/><v>2</v></c></row>"#,
            ),
        ],
        ..Default::default()
    };
    let dir = TempDir::new();
    let input = book.write(&dir, "in.xlsx").unwrap();
    for (at, want) in [
        (
            "Data!2:2",
            [
                r#"<c r="A1"><f ca="1">Data!A1</f><v>1</v></c>"#,
                r#"<c r="A2"><f>Data!A3</f><v>2</v></c>"#,
            ],
        ),
        (
            "Data!1:1",
            [
                r#"<c r="A1"><f t="shared" ca="1" ref="A1:A2" si="0">Data!A2</f><v>1</v></c>"#,
                r#"<c r="A2"><f t="shared" si="0"/><v>2</v></c>"#,
            ],
        ),
    ] {
        let out = dir.file("out.xlsx");
        let insert: Box<dyn Spec> = Box::new(RowInsert {
            at: at_rows(at),
            position: Position(BEFORE.into()),
            ..Default::default()
        });
        let opt = Options {
            out: out.clone(),
            ..Default::default()
        };
        run(&input, &mut xlsx_ops::new_plan(vec![insert]), &opt).unwrap();
        let parts = parts(&std::fs::read(&out).unwrap()).unwrap();
        let got = String::from_utf8(parts["xl/worksheets/sheet2.xml"].clone()).unwrap();
        for w in want {
            assert!(got.contains(w), "{at}: {got} lacks {w}");
        }
    }
}
