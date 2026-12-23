//! Edits of sheets that hold an array formula, a merge or a style reference
//! the file does not support.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::TempDir;
use xlsx_ops::{CellMerge, CellSet, CellSplit, Grid, RangeClear, RangeSet, at_cell, at_range, num};

/// sheet_after applies ops to the sheet S as one plan and returns its text,
/// or the refusal's code and path.
fn sheet_after(sheet: &Sheet, ops: &[LawOp]) -> Result<String, (String, String)> {
    let book = Book {
        xfs: vec![0, 14],
        sheets: vec![Sheet {
            name: "S".into(),
            ..sheet.clone()
        }],
        ..Default::default()
    };
    let dir = TempDir::new();
    let src = book.write(&dir, "in.xlsx").unwrap();
    law_apply(&src, &src, ops).map_err(|e| {
        let e = refusal(&e).unwrap_or_else(|| panic!("{e}"));
        (e.code.to_string(), e.path.to_string())
    })?;
    let pkg = opc::open_bytes(&file_bytes(&src), opc::default_limits()).unwrap();
    let part = pkg.part("/xl/worksheets/sheet1.xml").unwrap();
    let text = part.original_shared().unwrap().unwrap();
    Ok(text.text().unwrap().to_string())
}

/// set is cell.set of a number at a cell.
fn set(at: &str, n: f64) -> LawOp {
    law_op(CellSet {
        at: at_cell(at),
        value: num(n),
    })
}

/// clear is range.clear of a range.
fn clear(at: &str) -> LawOp {
    law_op(RangeClear { at: at_range(at) })
}

/// merge is cell.merge of a range.
fn merge(at: &str) -> LawOp {
    law_op(CellMerge { at: at_range(at) })
}

/// refused is a refusal of the first operation at path.
fn refused(code: &str, path: &str) -> Result<String, (String, String)> {
    Err((code.to_string(), format!("ops[0].{path}")))
}

/// Once a plan has cleared an array formula, its cells take values and
/// merges; before that they refuse.
#[test]
fn cleared_array_frees_its_cells() {
    let sheet = Sheet {
        rows: concat!(
            r#"<row r="1"><c r="A1"><f t="array" ref="A1:A3">B1:B3</f><v>1</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row>"#
        )
        .into(),
        ..Default::default()
    };
    assert_eq!(
        sheet_after(&sheet, &[set("S!A2", 7.0)]),
        refused("operation_failed", "at")
    );
    let ops = [
        clear("S!A1:A3"),
        set("S!A2", 7.0),
        law_op(RangeSet {
            at: at_range("S!A3"),
            values: Grid(vec![vec![num(8.0)]]),
        }),
        clear("S!A3"),
        merge("S!A1:B1"),
    ];
    let x = sheet_after(&sheet, &ops).unwrap();
    assert!(x.contains(r#"<c r="A2"><v>7</v></c>"#) && x.contains(r#"<mergeCell ref="A1:B1"/>"#));
}

/// A table may take the cells of an array formula the plan has cleared;
/// before that they refuse it.
#[test]
fn cleared_array_frees_its_cells_for_a_table() {
    let sheet = Sheet {
        rows: concat!(
            r#"<row r="1"><c r="A1"><f t="array" ref="A1:B3">D1:E3</f><v>1</v></c><c r="B1"><v>1</v></c></row>"#,
            r#"<row r="2"><c r="A2"><v>2</v></c></row><row r="3"><c r="A3"><v>3</v></c></row>"#
        )
        .into(),
        ..Default::default()
    };
    let add = || {
        law_op(xlsx_ops::TableAdd {
            at: at_range("S!A1:B3"),
            name: "Costs".into(),
            ..Default::default()
        })
    };
    assert_eq!(
        sheet_after(&sheet, &[add()]),
        refused("operation_failed", "at")
    );
    let text = |s: &str| xlsx_ops::str(s);
    let values = RangeSet {
        at: at_range("S!A1:B3"),
        values: Grid(vec![
            vec![text("Item"), text("Cost")],
            vec![num(1.0), num(2.0)],
            vec![num(3.0), num(4.0)],
        ]),
    };
    let x = sheet_after(&sheet, &[clear("S!A1:B3"), law_op(values), add()]).unwrap();
    assert!(!x.contains(r#"t="array""#) && x.contains(r#"<tableParts count="1">"#));
}

/// A mergeCell whose ref does not parse refuses the merge operations alone;
/// cells are edited and the element stays.
#[test]
fn unreadable_merge_ref() {
    const MERGES: &str =
        r#"<mergeCells count="2"><mergeCell ref="bogus"/><mergeCell ref="C1:D1"/></mergeCells>"#;
    let sheet = Sheet {
        rows: r#"<row r="1"><c r="A1"><v>1</v></c></row>"#.into(),
        tail: MERGES.into(),
        ..Default::default()
    };
    let x = sheet_after(&sheet, &[set("S!A1", 2.0)]).unwrap();
    assert!(x.contains(r#"<c r="A1"><v>2</v></c>"#) && x.contains(MERGES));
    let split = law_op(CellSplit {
        at: at_range("S!C1:D1"),
    });
    for op in [merge("S!A3:B3"), split] {
        assert_eq!(
            sheet_after(&sheet, &[op]),
            refused("unreadable_target", "at")
        );
    }
}

/// A new cell takes the style of its row or column when cellXfs has it, else
/// style 0.
#[test]
fn new_cell_style() {
    let styled = r#"<c r="A1" s="1"><v>5</v></c>"#;
    let plain = r#"<c r="A1"><v>5</v></c>"#;
    for (row, col, want) in [
        (r#" s="1" customFormat="1""#, "", styled),
        (r#" s="-3" customFormat="1""#, "", plain),
        (r#" s="77" customFormat="1""#, "", plain),
        ("", "1", styled),
        ("", "-1", plain),
        ("", "77", plain),
    ] {
        let mut sheet = Sheet {
            rows: format!(r#"<row r="1"{row}/>"#),
            ..Default::default()
        };
        if !col.is_empty() {
            sheet.head = format!(r#"<cols><col min="1" max="1" width="9" style="{col}"/></cols>"#);
        }
        let x = sheet_after(&sheet, &[set("S!A1", 5.0)]).unwrap();
        assert!(x.contains(want), "row{row}, column {col:?}: {x}");
    }
}
