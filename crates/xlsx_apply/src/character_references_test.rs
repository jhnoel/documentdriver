//! Formulas whose text is written with character references.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use xlsx_ops::{SheetDelete, TableDelete, at_sheet, at_table};

/// char_ref_book is a table Sales on Budget and a sheet Other whose A1 has
/// formula f, as written ("" for none).
fn char_ref_book(f: &str) -> Book {
    let f = if f.is_empty() {
        String::new()
    } else {
        format!("<f>{f}</f>")
    };
    Book {
        sheets: vec![
            Sheet {
                name: "Budget".into(),
                dimension: "A1:A2".into(),
                rows: r#"<row r="1"><c r="A1" t="inlineStr"><is><t>Qty</t></is></c></row><row r="2"><c r="A2"><v>1</v></c></row>"#.into(),
                tables: vec![r#"<table id="1" name="Sales" displayName="Sales" ref="A1:A2"><tableColumns count="1"><tableColumn id="1" name="Qty"/></tableColumns></table>"#.into()],
                ..Default::default()
            },
            Sheet {
                name: "Other".into(),
                dimension: "A1".into(),
                rows: format!(r#"<row r="1"><c r="A1">{f}<v>2</v></c></row>"#),
                ..Default::default()
            },
        ],
        ..Default::default()
    }
}

/// A reference to the table is found when characters of its name are
/// written as character references, in a cell formula and in an extension
/// list; other character references do not keep the table.
#[test]
fn table_delete_character_references() {
    let mut ext = char_ref_book("");
    ext.sheets[1].end = r#"<extLst><ext uri="{0}" xmlns:xm="http://schemas.microsoft.com/office/excel/2006/main"><xm:f>S&#97;les[Qty]</xm:f></ext></extLst>"#.into();
    for (name, book, want) in [
        (
            "decimal",
            char_ref_book("SUM(S&#97;les[Qty])"),
            "formula Other!A1",
        ),
        (
            "hexadecimal",
            char_ref_book("SUM(&#x53;ales[Qty])"),
            "formula Other!A1",
        ),
        ("extension list", ext, "extension list of sheet:Other"),
        ("another text", char_ref_book("&#34;a&#34;"), ""),
    ] {
        let op = law_op(TableDelete {
            at: at_table("table:Sales"),
        });
        let got = book_run(&book, &[op]).err();
        let detail = got.as_ref().map(|e| refusal(e).expect(name).detail);
        assert_eq!(detail.unwrap_or_default(), want, "{name}: {got:?}");
    }
}

/// A reference to a deleted sheet is rewritten when its "!" is written as a
/// character reference.
#[test]
fn sheet_delete_character_references() {
    let op = law_op(SheetDelete {
        at: at_sheet("sheet:Budget"),
    });
    let parts = book_run(&char_ref_book("1+Budget&#33;A2"), &[op]).unwrap();
    let x = &parts["/xl/worksheets/sheet2.xml"];
    assert!(x.contains("<f>1+#REF!</f>"), "sheet\n{x}");
}
