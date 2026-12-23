//! Structural edits and how large they may make a worksheet.
use crate::testbook::{Book, Sheet};
use laws::TempDir;
use xlsx_formula::{Edit, EditKind};
use xlsx_ops::{BEFORE, CellSet, Position, RowInsert, Spec, at_cell, at_rows, fx};

// An edit that takes a shared group apart into more text than the
// operation has room for is refused, naming the part, on the edited sheet
// and on another; one that fits, and one without a bound, is made.
#[test]
fn room_for_shared_formulas() {
    let rows = |text: &str| {
        let mut b = format!(
            r#"<row r="1"><c r="B1"><f t="shared" ref="B1:B50" si="0">{text}</f></c></row>"#
        );
        for r in 2..=50 {
            b += &format!(r#"<row r="{r}"><c r="B{r}"><f t="shared" si="0"/></c></row>"#);
        }
        b
    };
    let far: Vec<_> = (100..140).map(|r| format!("Data!A{r}")).collect();
    let far = far.join("+");
    let sheet = |name: &str, rows: &str| Sheet {
        name: name.into(),
        rows: rows.into(),
        ..Default::default()
    };
    let dir = TempDir::new();
    for (text, on, at) in [(far.replace("Data!", ""), "Other", 110), (far, "Data", 120)] {
        for room in [0, 1000, 100000] {
            let book = Book {
                sheets: vec![
                    sheet("Data", r#"<row r="1"><c r="A1"><v>1</v></c></row>"#),
                    sheet("Other", &rows(&text)),
                ],
                ..Default::default()
            };
            let input = book.write(&dir, "in.xlsx").unwrap();
            let ws = xlsx_edit::new(&opc::open(&input).unwrap()).unwrap();
            ws.set_room(room);
            let e = Edit {
                sheet: on.into(),
                kind: EditKind::InsertRows,
                at,
                count: 1,
            };
            let done = xlsx_shift::apply(&ws, &e);
            let large = done
                .as_ref()
                .err()
                .and_then(|err| err.with_as(|t: &xlsx_shift::TooLarge| t.clone()));
            let want = (room == 1000).then(|| xlsx_shift::TooLarge {
                part: "/xl/worksheets/sheet2.xml".into(),
                room,
            });
            assert_eq!(large, want, "{on} {room}");
            assert_eq!(done.is_err(), want.is_some(), "{on} {room}");
        }
    }
}

// A plan whose shared formulas would take more than a part may hold is
// refused before they are written, in the words of the save.
#[test]
fn shared_formulas_over_the_part_limit() {
    let long = "x".repeat(8000);
    let mut rows = format!(
        r#"<row r="1"><c r="B1"><f t="shared" ref="B1:B40000" si="0">"{long}"&amp;A3</f></c></row>"#
    );
    for r in 2..=40000 {
        rows += &format!(r#"<row r="{r}"><c r="B{r}"><f t="shared" si="0"/></c></row>"#);
    }
    let book = Book {
        sheets: vec![Sheet {
            name: "Data".into(),
            rows,
            ..Default::default()
        }],
        ..Default::default()
    };
    let dir = TempDir::new();
    let input = book.write(&dir, "in.xlsx").unwrap();
    let insert = RowInsert {
        at: at_rows("Data!20000:20000"),
        position: Position(BEFORE.into()),
        ..Default::default()
    };
    let set = CellSet {
        at: at_cell("Data!B1"),
        value: fx("=1"),
    };
    let specs: [Box<dyn Spec>; 2] = [Box::new(insert), Box::new(set)];
    for spec in specs {
        let opt = crate::Options {
            dry_run: true,
            ..Default::default()
        };
        let err = crate::run(&input, &mut xlsx_ops::new_plan(vec![spec]), &opt)
            .err()
            .unwrap();
        let got = err.with_as(|e: &cli::Error| (e.code.to_string(), e.message.clone()));
        let want = "/xl/worksheets/sheet1.xml cannot be read: the package exceeds a safety limit: part decompresses to more than 268435456 bytes";
        assert_eq!(
            got,
            Some((cli::CODE_INVALID_DOCUMENT.to_string(), want.to_string()))
        );
    }
}
