//! The formulas of conditional format thresholds (cfvo).
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use xlsx_ops::{
    BEFORE, Position, RowInsert, SheetDelete, SheetRename, TableDelete, at_rows, at_sheet, at_table,
};

/// threshold_book has a colour scale on Budget whose thresholds are a
/// minimum, a percent, a formula of the sheet itself and one of Other, and
/// an icon set with number thresholds and a formula of Other after "=".
fn threshold_book() -> Book {
    Book {
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                dimension: "A5".into(),
                rows: r#"<row r="5"><c r="A5"><v>1</v></c></row>"#.into(),
                tail: concat!(
                    r#"<conditionalFormatting sqref="A1:A9"><cfRule type="colorScale" priority="1"><colorScale>"#,
                    r#"<cfvo type="min" val="B5"/><cfvo type="percent" val="50"/><cfvo type="formula" val="$C$5&gt;0"/>"#,
                    r#"<cfvo type='num' val='Other!$A$5&amp;"&apos;"'/></colorScale></cfRule>"#,
                    r#"<cfRule type="iconSet" priority="2"><iconSet><cfvo type="percentile" val="33.0"/><cfvo type="num" val=" 1E+3"/><cfvo type="formula" val="=Other!$C$5"/></iconSet></cfRule></conditionalFormatting>"#
                )
                .into(),
                ..Default::default()
            },
            Sheet {
                name: "Other".into(),
                dimension: "A5".into(),
                rows: r#"<row r="5"><c r="A5"><v>5</v></c></row>"#.into(),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// The formula of a conditional format threshold follows a row insert on
/// its own sheet and on another, a sheet rename and a sheet delete, escaped
/// for its attribute; numbers stay as written.
#[test]
fn threshold_formulas() {
    let own = r#"val="$C$5&gt;0""#;
    let other = r#"val='Other!$A$5&amp;"&apos;"'"#;
    let signed = r#"val="=Other!$C$5""#;
    let insert = |at: &str| {
        law_op(RowInsert {
            at: at_rows(at),
            position: Position(BEFORE.into()),
            ..Default::default()
        })
    };
    let rename = law_op(SheetRename {
        at: at_sheet("sheet:Other"),
        name: "Two words".into(),
    });
    let delete = law_op(SheetDelete {
        at: at_sheet("sheet:Other"),
    });
    for (name, op, want) in [
        (
            "own sheet",
            insert("Budget!2:2"),
            [r#"val="$C$6&gt;0""#, other, signed],
        ),
        (
            "other sheet",
            insert("Other!2:2"),
            [
                own,
                r#"val='Other!$A$6&amp;"&apos;"'"#,
                r#"val="=Other!$C$6""#,
            ],
        ),
        (
            "rename",
            rename,
            [
                own,
                r#"val='&apos;Two words&apos;!$A$5&amp;"&apos;"'"#,
                r#"val="='Two words'!$C$5""#,
            ],
        ),
        (
            "delete",
            delete,
            [own, r#"val='#REF!&amp;"&apos;"'"#, r#"val="=#REF!""#],
        ),
    ] {
        let parts = book_run(&threshold_book(), &[op]).unwrap_or_else(|e| panic!("{name}: {e}"));
        let x = &parts["/xl/worksheets/sheet1.xml"];
        let kept = [
            r#"type="min" val="B5""#,
            r#"val="50""#,
            r#"val="33.0""#,
            r#"val=" 1E+3""#,
        ];
        for w in want.iter().chain(&kept) {
            assert!(x.contains(w), "{name}: no {w} in\n{x}");
        }
    }
}

/// A threshold that refers to a table keeps the table from being deleted.
#[test]
fn threshold_table_delete() {
    let book = Book {
        sheets: vec![Sheet {
            name: "Budget".into(),
            dimension: "A1:A2".into(),
            rows: r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Qty</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>"#.into(),
            tail: r#"<conditionalFormatting sqref="D1"><cfRule type="dataBar" priority="1"><dataBar><cfvo type="min"/><cfvo type="formula" val="MAX(Sales[Qty])"/><color rgb="FF638EC6"/></dataBar></cfRule></conditionalFormatting>"#.into(),
            tables: vec![r#"<table id="1" name="Sales" displayName="Sales" ref="A1:A2"><tableColumns count="1"><tableColumn id="1" name="Qty"/></tableColumns></table>"#.into()],
            ..Default::default()
        }],
        ..Default::default()
    };
    let op = law_op(TableDelete {
        at: at_table("table:Sales"),
    });
    let e = refusal(&book_run(&book, &[op]).unwrap_err()).unwrap();
    assert_eq!(
        (e.code.as_str(), e.detail.as_str()),
        (
            cli::CODE_OPERATION_FAILED,
            "conditional format sheet:Budget"
        )
    );
}
