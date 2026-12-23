//! The scaling gate of the structural edits: the references they rewrite
//! cost linearly.
use crate::scaling_test::{ONE_CELL, UNIT_ROWS, dry_run, scales, sheet, sst, table_sheets};
use crate::testbook::{Book, grid};
use std::fmt::Write as _;
use xlsx_ops::{BEFORE, Position, Spec, at_cols, at_rows, at_sheet};

/// shift_names_book is a small Budget sheet and n workbook-scoped defined
/// names, Shift_k pointing at Budget!$B$(k+1), so that inserting or
/// deleting row 1 or column A rewrites every one of them (none turns into
/// #REF!).
fn shift_names_book(n: usize) -> Book {
    let mut defined_names = String::new();
    for k in 1..=n {
        write!(
            defined_names,
            r#"<definedName name="Shift_{k}">Budget!$B${}</definedName>"#,
            k + 1
        )
        .unwrap();
    }
    Book {
        sst: sst(),
        defined_names,
        sheets: vec![sheet("Budget", grid(2, 2))],
        ..Book::default()
    }
}

/// shift_others_book is a small Budget sheet and a sheet Other of n rows,
/// each holding one formula that points at Budget (=Budget!$B$(k+1)), so
/// that the same edits rewrite n formulas on another sheet.
fn shift_others_book(n: usize) -> Book {
    let mut rows = String::new();
    for k in 1..=n {
        write!(
            rows,
            r#"<row r="{k}"><c r="A{k}"><f>Budget!$B${}</f><v>0</v></c></row>"#,
            k + 1
        )
        .unwrap();
    }
    Book {
        sst: sst(),
        sheets: vec![sheet("Budget", grid(2, 2)), sheet("Other", rows)],
        ..Book::default()
    }
}

/// shifts checks op, which moves every reference of the shift books.
fn shifts(test: &str, name: &str, op: &dyn Fn() -> Box<dyn Spec>) {
    let test = format!("scaling_shift_test::{test}");
    scales(
        &test,
        &format!("{name}, every defined name shifted"),
        &|n| dry_run(|| shift_names_book(n), vec![op()]),
    );
    scales(
        &test,
        &format!("{name}, a formula per row of another sheet shifted"),
        &|n| dry_run(|| shift_others_book(n), vec![op()]),
    );
}

// A structural edit that rewrites every defined name of the workbook is
// linear in the names (one unit is one name), not a walk of every name and
// a workbook handle per rewritten name; and one that rewrites a formula
// per row of another sheet is linear in those formulas.

#[test]
fn scaling_shift_row_insert() {
    shifts("scaling_shift_row_insert", "row.insert", &|| {
        Box::new(xlsx_ops::RowInsert {
            at: at_rows("Budget!1:1"),
            position: Position(BEFORE.into()),
            ..Default::default()
        })
    });
}

#[test]
fn scaling_shift_row_delete() {
    shifts("scaling_shift_row_delete", "row.delete", &|| {
        Box::new(xlsx_ops::RowDelete {
            at: at_rows("Budget!1:1"),
        })
    });
}

#[test]
fn scaling_shift_column_insert() {
    shifts("scaling_shift_column_insert", "column.insert", &|| {
        Box::new(xlsx_ops::ColumnInsert {
            at: at_cols("Budget!A:A"),
            position: Position(BEFORE.into()),
            ..Default::default()
        })
    });
}

#[test]
fn scaling_shift_column_delete() {
    shifts("scaling_shift_column_delete", "column.delete", &|| {
        Box::new(xlsx_ops::ColumnDelete {
            at: at_cols("Budget!A:A"),
        })
    });
}

/// gone_book is a sheet Use of rows rows, each with a formula on the sheet
/// Gone.
fn gone_book(rows: usize) -> Book {
    let mut data = String::new();
    for r in 1..=rows {
        write!(data, r#"<row r="{r}"><c r="A{r}"><f>Gone!A1+{r}</f><v>1</v></c><c r="B{r}"><v>{r}</v></c></row>"#).unwrap();
    }
    Book {
        sheets: vec![sheet("Use", data), sheet("Gone", ONE_CELL.into())],
        ..Book::default()
    }
}

/// sheet.delete is linear in the cells whose formulas it rewrites (units
/// of UNIT_ROWS rows, each a formula on the deleted sheet) and in the sheets it
/// scans and walks (units of 4 sheets).
#[test]
fn scaling_sheet_delete() {
    let test = "scaling_shift_test::scaling_sheet_delete";
    let delete =
        |name| vec![Box::new(xlsx_ops::SheetDelete { at: at_sheet(name) }) as Box<dyn Spec>];
    scales(test, "sheet.delete, formulas", &|n| {
        dry_run(|| gone_book(n * UNIT_ROWS), delete("sheet:Gone"))
    });
    scales(test, "sheet.delete, many sheets", &|n| {
        dry_run(|| table_sheets(n / 4), delete("sheet:Sh_1"))
    });
}
