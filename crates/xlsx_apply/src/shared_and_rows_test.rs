//! Shared formulas whose master a plan rewrites, and the format of rows.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::TempDir;
use xlsx_ops::{CellSet, RangeClear, RangeFormat, SheetRename, at_cell, at_range, at_sheet, num};

/// part_after applies ops to book as one plan and returns the text of part.
fn part_after(book: &Book, ops: &[LawOp], part: &str) -> String {
    let dir = TempDir::new();
    let src = book.write(&dir, "in.xlsx").unwrap();
    law_apply(&src, &src, ops).unwrap();
    let pkg = opc::open_bytes(&file_bytes(&src), opc::default_limits()).unwrap();
    let text = pkg.part(part).unwrap().original_shared().unwrap().unwrap();
    text.text().unwrap().to_string()
}

/// sheet is a worksheet named name holding rows.
fn sheet(name: &str, rows: &str) -> Sheet {
    Sheet {
        name: name.into(),
        rows: rows.into(),
        ..Default::default()
    }
}

const SHEET1: &str = "/xl/worksheets/sheet1.xml";

/// The members of a shared formula are written out from the text its master
/// has when it is overwritten, after the operations before it.
#[test]
fn unshare_takes_current_master() {
    let rows = concat!(
        r#"<row r="1"><c r="A1"><f t="shared" ref="A1:A3" si="0">Old!B1+1</f><v>1</v></c></row>"#,
        r#"<row r="2"><c r="A2"><f t="shared" si="0"/><v>1</v></c></row>"#,
        r#"<row r="3"><c r="A3"><f t="shared" si="0"/><v>1</v></c></row>"#
    );
    let book = Book {
        sheets: vec![sheet("S", rows), sheet("Old", "")],
        ..Default::default()
    };
    let ops = [
        law_op(SheetRename {
            at: at_sheet("sheet:Old"),
            name: "New".into(),
        }),
        law_op(RangeClear {
            at: at_range("S!A1"),
        }),
    ];
    let x = part_after(&book, &ops, SHEET1);
    assert!(
        x.contains("<f>New!B2+1</f>") && x.contains("<f>New!B3+1</f>"),
        "{x}"
    );
}

/// Clearing a cell that an earlier operation gave a value leaves the
/// formulas inside its former shared range alone.
#[test]
fn unshare_former_master() {
    const INNER: &str = r#"<c r="B2"><f t="shared" si="0"/><v>2</v></c>"#;
    let rows = [
        r#"<row r="1"><c r="A1"><f t="shared" ref="A1:B2" si="1">X1+1</f><v>1</v></c><c r="B1"><f t="shared" ref="B1:B2" si="0">Y1*2</f><v>2</v></c></row>"#,
        r#"<row r="2"><c r="A2"><f t="shared" si="1"/><v>1</v></c>"#,
        INNER,
        "</row>",
    ]
    .concat();
    let book = Book {
        sheets: vec![sheet("S", &rows)],
        ..Default::default()
    };
    let ops = [
        law_op(CellSet {
            at: at_cell("S!A1"),
            value: num(5.0),
        }),
        law_op(RangeClear {
            at: at_range("S!A1"),
        }),
    ];
    let x = part_after(&book, &ops, SHEET1);
    assert!(x.contains(INNER) && x.contains("<f>X2+1</f>"), "{x}");
}

/// A row's s counts only with customFormat: a row without it takes the new
/// format over style 0.
#[test]
fn format_of_row_without_custom_format() {
    let last_xf = |row: &str| {
        let book = Book {
            xfs: vec![0, 14],
            sheets: vec![sheet("S", row)],
            ..Default::default()
        };
        let op = law_op(RangeFormat {
            at: at_range("S!1:1"),
            bold: flag(true),
            ..Default::default()
        });
        let x = part_after(&book, &[op], "/xl/styles.xml");
        let xfs = &x[..x.find("</cellXfs>").unwrap()];
        xfs[xfs.rfind("<xf").unwrap()..].to_string()
    };
    let plain = last_xf(r#"<row r="1" s="1"/>"#);
    assert!(plain.contains(r#"numFmtId="0""#), "{plain}");
    let custom = last_xf(r#"<row r="1" s="1" customFormat="1"/>"#);
    assert!(custom.contains(r#"numFmtId="14""#), "{custom}");
}
