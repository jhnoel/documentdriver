//! The scaling gate of xlsx apply: an operation costs at most linearly
//! more on a workbook of four times the units, in memory and, with
//! LAWS_TIME_VERDICT=1, in time. The cases on units of a sheet and on
//! structural edits are in scaling_units_test and scaling_shift_test.
use crate::testbook::{Book, Sheet, grid};
use crate::*;
use gostd::Result;
use laws::{Setup, TempDir};
use std::cell::RefCell;
use std::fmt::Write as _;
use xlsx_ops::{Position, Spec, at_cell, at_range, at_rows, at_sheet, num};

/// Run is what a setup returns: the operation to measure, or its failure.
pub(crate) type Run = Result<Box<dyn Fn() -> Result<()>>>;

/// scales checks the memory of name; test is the calling test's path in
/// this crate.
pub(crate) fn scales(test: &str, name: &str, setup: Setup) {
    laws::scales(test, &format!("xlsx apply {name}"), setup);
}

/// time_scales checks the time of name; test is as for scales.
pub(crate) fn time_scales(test: &str, name: &str, setup: Setup) {
    laws::time_scales(test, &format!("xlsx apply {name}"), setup);
}

/// built is the file of book, built on a thread of its own: a thread has a
/// heap of its own, so the operation measured cannot take the memory that
/// building freed, which would not count as growth.
pub(crate) fn built(book: impl FnOnce() -> Book + Send) -> Vec<u8> {
    let build = || book().bytes().unwrap_or_else(|e| panic!("the book: {e}"));
    std::thread::scope(|s| s.spawn(build).join()).expect("the book is built")
}

/// dry_run returns a dry run of the plan of specs on book.
pub(crate) fn dry_run(book: impl FnOnce() -> Book + Send, specs: Vec<Box<dyn Spec>>) -> Run {
    let dir = TempDir::new();
    running(
        dir,
        book,
        specs,
        Options {
            dry_run: true,
            ..Options::default()
        },
    )
}

/// saving returns a run of the plan of specs on book that writes its
/// output.
fn saving(book: impl FnOnce() -> Book + Send, specs: Vec<Box<dyn Spec>>) -> Run {
    let dir = TempDir::new();
    let out = dir.file("out.xlsx");
    running(
        dir,
        book,
        specs,
        Options {
            out,
            ..Options::default()
        },
    )
}

/// running is a run of the plan of specs on book, written to dir, which it
/// keeps.
fn running(
    dir: TempDir,
    book: impl FnOnce() -> Book + Send,
    specs: Vec<Box<dyn Spec>>,
    opt: Options,
) -> Run {
    let path = dir.file("in.xlsx");
    std::fs::write(&path, built(book))?;
    let mut plan = xlsx_ops::new_plan(specs);
    plan.author = "Bob".into();
    let plan = RefCell::new(plan);
    Ok(Box::new(move || {
        let _keep = &dir;
        run(&path, &mut plan.borrow_mut(), &opt).map(drop)
    }))
}

/// sst is the shared strings of the books here: one item.
pub(crate) fn sst() -> Option<Vec<String>> {
    Some(vec!["<t>x</t>".into()])
}

/// sheet is the sheet name holding rows.
pub(crate) fn sheet(name: &str, rows: String) -> Sheet {
    Sheet {
        name: name.into(),
        rows,
        ..Sheet::default()
    }
}

/// budget is a book of one sheet, Budget, of rows x cols numbers, with
/// tail after them.
pub(crate) fn budget(rows: usize, cols: usize, tail: String) -> Book {
    Book {
        sst: sst(),
        sheets: vec![Sheet {
            tail,
            ..sheet("Budget", grid(rows, cols))
        }],
        ..Book::default()
    }
}

/// UNIT_ROWS is the rows of a unit where one row is too small a unit: the
/// Go tests' 25 in a release build, 5 in a debug build, which is slow.
pub(crate) const UNIT_ROWS: usize = if cfg!(debug_assertions) { 5 } else { 25 };

/// ONE_CELL is the rows of a sheet of one number.
pub(crate) const ONE_CELL: &str = r#"<row r="1"><c r="A1"><v>1</v></c></row>"#;

/// table_sheets is a book of n sheets, Sh_1 and on, each of one cell and
/// one table.
pub(crate) fn table_sheets(n: usize) -> Book {
    let one = |i: usize| Sheet {
        tables: vec![format!(
            r#"<table id="{i}" name="T{i}" displayName="T{i}" ref="C1:C2"><autoFilter ref="C1:C2"/><tableColumns count="1"><tableColumn id="1" name="c"/></tableColumns></table>"#
        )],
        ..sheet(&format!("Sh_{i}"), ONE_CELL.into())
    };
    Book {
        sheets: (1..=n).map(one).collect(),
        ..Book::default()
    }
}

#[test]
fn scaling_cell_set() {
    scales("scaling_test::scaling_cell_set", "cell.set", &|n| {
        saving(
            || budget(n * UNIT_ROWS, 10, String::new()),
            vec![Box::new(xlsx_ops::CellSet {
                at: at_cell("Budget!C7"),
                value: num(1.0),
            })],
        )
    });
}

#[test]
fn scaling_row_insert() {
    scales("scaling_test::scaling_row_insert", "row.insert", &|n| {
        dry_run(
            || budget(n * UNIT_ROWS, 10, String::new()),
            vec![row_insert(2)],
        )
    });
}

/// row_insert inserts a row before row r of Budget.
fn row_insert(r: usize) -> Box<dyn Spec> {
    Box::new(xlsx_ops::RowInsert {
        at: at_rows(&format!("Budget!{r}:{r}")),
        position: Position(xlsx_ops::BEFORE.into()),
        ..Default::default()
    })
}

/// sheet.rename is linear in the workbook's parts: its guard looks up the
/// content type of every part (units of 4 sheets, each a worksheet with
/// one table), so a lookup that scans the content types stream per part
/// makes it quadratic.
#[test]
fn scaling_sheet_rename() {
    scales(
        "scaling_test::scaling_sheet_rename",
        "sheet.rename, many sheets",
        &|n| {
            dry_run(
                || table_sheets(n / 4),
                vec![Box::new(xlsx_ops::SheetRename {
                    at: at_sheet("sheet:Sh_1"),
                    name: "Renamed".into(),
                })],
            )
        },
    );
}

/// One cell.set in a workbook of many small sheets is linear in the
/// sheets: mapping the workbook's relationships once per sheet makes it
/// quadratic. Units of 4 sheets.
#[test]
fn scaling_many_sheets() {
    scales(
        "scaling_test::scaling_many_sheets",
        "cell.set, many sheets",
        &|n| {
            let sheets = move || {
                (1..=n / 4)
                    .map(|i| sheet(&format!("Sh_{i}"), ONE_CELL.into()))
                    .collect()
            };
            saving(
                || Book {
                    sheets: sheets(),
                    ..Book::default()
                },
                vec![Box::new(xlsx_ops::CellSet {
                    at: at_cell("Sh_1!B1"),
                    value: num(2.0),
                })],
            )
        },
    );
}

/// names_book is a book of sheets Budget and Other with n names scoped to
/// Budget.
fn names_book(n: usize) -> Book {
    let mut defined_names = String::new();
    for k in 1..=n {
        write!(
            defined_names,
            r#"<definedName name="Name_{k}" localSheetId="0">Budget!$A${k}</definedName>"#
        )
        .unwrap();
    }
    Book {
        sst: sst(),
        defined_names,
        sheets: vec![sheet("Budget", grid(2, 2)), sheet("Other", grid(1, 1))],
        ..Book::default()
    }
}

/// Reporting n changed sheet-scoped names in a workbook of n names is
/// linear: one lookup per name, not a scan of every name per changed name.
/// The time is the guard; a lookup holds no memory.
#[test]
fn scaling_changed_names() {
    let setup = |n: usize| -> Run {
        let data = std::rc::Rc::new(built(|| names_book(n)));
        let unit = |i| xlsx_ops::Unit {
            kind: xlsx_ops::UnitKind::UnitName,
            id: xlsx_model::name_id("Budget", &format!("Name_{i}")),
            ..Default::default()
        };
        let units: Vec<_> = (1..=n).map(unit).collect();
        Ok(Box::new(move || {
            let mut res = ApplyResult {
                units: units.clone(),
                ..Default::default()
            };
            finish_units(&mut res, &data, &data, &Origins::default())?;
            assert_eq!(res.changed_ids.len(), n, "names reported");
            Ok(())
        }))
    };
    scales(
        "scaling_test::scaling_changed_names",
        "changed names",
        &setup,
    );
    time_scales(
        "scaling_test::scaling_changed_names",
        "changed names",
        &setup,
    );
}

/// range_grid is range.set's values for rows rows of 8 cells: strings in
/// even columns and numbers in odd ones.
fn range_grid(rows: usize) -> xlsx_ops::Grid {
    let value = |i: usize| {
        if i.is_multiple_of(2) {
            xlsx_ops::str(&format!("s{i}"))
        } else {
            num(i as f64 + 0.125)
        }
    };
    xlsx_ops::Grid(
        (0..rows)
            .map(|r| (r * 8..r * 8 + 8).map(value).collect())
            .collect(),
    )
}

/// range.set into an empty sheet and range.format of whole columns are
/// linear in the cells they write (units of one row of 8 cells).
#[test]
fn scaling_range_cells() {
    let test = "scaling_test::scaling_range_cells";
    scales(test, "range.set, every cell of n rows", &|n| {
        let blank = || Book {
            sheets: vec![sheet("Budget", String::new())],
            ..Book::default()
        };
        dry_run(
            blank,
            vec![Box::new(xlsx_ops::RangeSet {
                at: at_range(&format!("Budget!A1:H{n}")),
                values: range_grid(n),
            })],
        )
    });
    scales(test, "range.format, whole columns of n rows", &|n| {
        let book = || Book {
            sst: None,
            ..budget(n, 8, String::new())
        };
        dry_run(
            book,
            vec![Box::new(xlsx_ops::RangeFormat {
                at: at_range("Budget!A:H"),
                bold: Some(true),
                ..Default::default()
            })],
        )
    });
}

/// other_names_book is a book of sheets Budget, Other and Third with n
/// workbook-scoped names on Other and n names scoped to Budget, each
/// naming one cell.
fn other_names_book(n: usize) -> Book {
    let mut defined_names = String::new();
    for k in 1..=n {
        write!(defined_names, r#"<definedName name="W_{k}">Other!$A${k}</definedName><definedName name="L_{k}" localSheetId="0">Budget!$A${k}</definedName>"#).unwrap();
    }
    Book {
        sst: sst(),
        defined_names,
        sheets: vec![
            sheet("Budget", grid(2, 2)),
            sheet("Other", grid(1, 1)),
            sheet("Third", grid(1, 1)),
        ],
        ..Book::default()
    }
}

/// sheet.rename and sheet.delete of a sheet that n defined names refer to
/// rewrite every one of them at a cost linear in the names (one unit is
/// two names), not with a walk of the workbook per rewritten name.
#[test]
fn scaling_sheet_names() {
    let check = |name: &str, op: &dyn Fn() -> Box<dyn Spec>| {
        let setup = |n| dry_run(|| other_names_book(n), vec![op()]);
        scales("scaling_test::scaling_sheet_names", name, &setup);
        time_scales("scaling_test::scaling_sheet_names", name, &setup);
    };
    let at = || at_sheet(&xlsx_model::sheet_id("Other"));
    check("sheet.rename, many names", &|| {
        Box::new(xlsx_ops::SheetRename {
            at: at(),
            name: "Renamed".into(),
        })
    });
    check("sheet.delete, many names", &|| {
        Box::new(xlsx_ops::SheetDelete { at: at() })
    });
}

/// growing_book is a sheet Budget of rows rows of 3 long texts, 4 KB a row:
/// at laws::LARGE rows its text is 4 times laws::FLOOR_KB, so that keeping
/// one text per operation shows, in few enough cells for a debug build.
fn growing_book(rows: usize) -> Book {
    let text = "x".repeat(1300);
    let mut data = String::new();
    for r in 1..=rows {
        write!(data, r#"<row r="{r}">"#).unwrap();
        for c in ["A", "B", "C"] {
            write!(
                data,
                r#"<c r="{c}{r}" t="inlineStr"><is><t>{text}</t></is></c>"#
            )
            .unwrap();
        }
        data += "</row>";
    }
    Book {
        sheets: vec![sheet("Budget", data)],
        ..Book::default()
    }
}

/// growing checks operations on a growing sheet: n rows and n/100
/// operations, the i-th op(i). The memory is a few copies of one sheet,
/// whatever the number of operations: a pipeline that keeps one sheet text
/// per operation needs 16 times as much for 4 times the units, where a
/// fixed number of operations would show 4. The time is not a law here:
/// each operation reads the sheet.
fn growing(test: &str, name: &str, op: &dyn Fn(usize) -> Box<dyn Spec>) {
    scales(
        &format!("scaling_test::{test}"),
        &format!("{name}, operations on a growing sheet"),
        &|n| dry_run(|| growing_book(n), (1..=n / 100).map(op).collect()),
    );
}

/// insert_at is the growing sheet's i-th row.insert.
fn insert_at(i: usize) -> Box<dyn Spec> {
    row_insert(i * 50)
}

/// set_at is the growing sheet's i-th cell.set.
fn set_at(i: usize) -> Box<dyn Spec> {
    Box::new(xlsx_ops::CellSet {
        at: at_cell(&format!("Budget!B{}", i * 90)),
        value: num(i as f64),
    })
}

#[test]
fn scaling_growing_row_insert() {
    growing("scaling_growing_row_insert", "row.insert", &insert_at);
}

#[test]
fn scaling_growing_cell_set() {
    growing("scaling_growing_cell_set", "cell.set", &set_at);
}

/// An edit in place before each rewrite, which has to take it in.
#[test]
fn scaling_growing_both() {
    growing("scaling_growing_both", "cell.set and row.insert", &|i| {
        if i.is_multiple_of(2) {
            insert_at(i)
        } else {
            set_at(i)
        }
    });
}

/// tables_book is a sheet of n tables, one below the other, each read
/// by a formula beside it.
fn tables_book(n: usize) -> Book {
    let (mut rows, mut tables) = (String::new(), Vec::new());
    for k in 0..n {
        let r = 2 * k + 1;
        write!(
            rows,
            r#"<row r="{r}"><c r="A{r}" t="inlineStr"><is><t>Item</t></is></c><c r="C{r}"><f>SUM(Block{k}_x[Item])</f></c></row><row r="{}"><c r="A{}"><v>1</v></c></row>"#,
            r + 1,
            r + 1
        )
        .unwrap();
        tables.push(format!(
            r#"<table id="{}" name="Block{k}_x" displayName="Block{k}_x" ref="A{r}:A{}"><tableColumns count="1"><tableColumn id="1" name="Item"/></tableColumns></table>"#,
            k + 1,
            r + 1
        ));
    }
    let mut budget = sheet("Budget", rows);
    budget.tables = tables;
    Book {
        sst: sst(),
        sheets: vec![budget],
        ..Book::default()
    }
}

/// Copying a sheet's tables is linear in the tables and in the formulas that
/// read them, not a scan of every table per formula.
#[test]
fn scaling_sheet_duplicate_tables() {
    let name = "sheet.duplicate, many tables";
    let setup: Setup = &|n| {
        let copy = xlsx_ops::SheetDuplicate {
            at: at_sheet("sheet:Budget"),
            name: "Copy".into(),
            ..Default::default()
        };
        dry_run(|| tables_book(n), vec![Box::new(copy)])
    };
    scales("scaling_test::scaling_sheet_duplicate_tables", name, setup);
    time_scales("scaling_test::scaling_sheet_duplicate_tables", name, setup);
}

/// Copying a sheet's scoped names, and reporting each copy as changed, is
/// linear in the names, not a scan of every name per copied one.
#[test]
fn scaling_sheet_duplicate_names() {
    let name = "sheet.duplicate, many sheet-scoped names";
    let setup: Setup = &|n| {
        let copy = xlsx_ops::SheetDuplicate {
            at: at_sheet("sheet:Budget"),
            name: "Copy".into(),
            ..Default::default()
        };
        dry_run(|| names_book(n), vec![Box::new(copy)])
    };
    scales("scaling_test::scaling_sheet_duplicate_names", name, setup);
    time_scales("scaling_test::scaling_sheet_duplicate_names", name, setup);
}

/// Reading back what a text.replace changed is one scan of the sheet for
/// all its changed cells, not one each: n rows whose every other text
/// changes, no two changed cells next to each other.
#[test]
fn scaling_changed_cells() {
    let (test, name) = (
        "scaling_test::scaling_changed_cells",
        "text.replace, every other row",
    );
    let setup: Setup = &|n| {
        let text = |r: usize| {
            if r.is_multiple_of(2) {
                "old text"
            } else {
                "other"
            }
        };
        let rows = (1..=n).map(|r| format!(r#"<row r="{r}"><c r="A{r}" t="inlineStr"><is><t>{}</t></is></c><c r="B{r}"><v>{r}</v></c></row>"#, text(r))).collect();
        let op = xlsx_ops::TextReplace {
            at: xlsx_ops::at_text("sheet:Budget"),
            select: "old".into(),
            with: "new".into(),
            all: true,
            ..Default::default()
        };
        dry_run(
            || Book {
                sheets: vec![sheet("Budget", rows)],
                ..Book::default()
            },
            vec![Box::new(op)],
        )
    };
    scales(test, name, setup);
    time_scales(test, name, setup);
}

/// Renaming a sheet that n hyperlinks of another point to reports each
/// link's cell, and compares it with the input's, in one scan of each.
#[test]
fn scaling_changed_links() {
    let (test, name) = (
        "scaling_test::scaling_changed_links",
        "sheet.rename, many hyperlinks to it",
    );
    let setup: Setup = &|n| {
        let links: String = (1..=n)
            .map(|r| format!(r#"<hyperlink ref="A{r}" location="Other!A{r}"/>"#))
            .collect();
        let tail = format!("<hyperlinks>{links}</hyperlinks>");
        let book = || Book {
            sheets: vec![
                Sheet {
                    tail,
                    ..sheet("Budget", grid(n, 1))
                },
                sheet("Other", grid(1, 1)),
            ],
            ..Book::default()
        };
        dry_run(
            book,
            vec![Box::new(xlsx_ops::SheetRename {
                at: at_sheet("sheet:Other"),
                name: "Renamed".into(),
            })],
        )
    };
    scales(test, name, setup);
    time_scales(test, name, setup);
}

/// Writes after a delete that left a #REF! in n formulas do not look
/// through all n each: n/4 cell.set.
#[test]
fn scaling_writes_among_ref_errors() {
    let (test, name) = (
        "scaling_test::scaling_writes_among_ref_errors",
        "cell.set, many ref_errors",
    );
    let setup: Setup = &|n| {
        let rows = (1..=n)
            .map(|r| format!(r#"<row r="{r}"><c r="A{r}"><f>Other!$A$2+{r}</f><v>1</v></c></row>"#))
            .collect();
        let mut specs: Vec<Box<dyn Spec>> = vec![Box::new(xlsx_ops::RowDelete {
            at: at_rows("Other!2:2"),
        })];
        specs.extend((1..=n / 4).map(|r| {
            Box::new(xlsx_ops::CellSet {
                at: at_cell(&format!("Budget!A{r}")),
                value: num(1.0),
            }) as Box<dyn Spec>
        }));
        dry_run(
            || Book {
                sheets: vec![sheet("Budget", rows), sheet("Other", grid(3, 1))],
                ..Book::default()
            },
            specs,
        )
    };
    scales(test, name, setup);
    time_scales(test, name, setup);
}
