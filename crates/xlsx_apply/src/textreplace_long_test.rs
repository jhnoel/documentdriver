//! text.replace on long texts.
use crate::laws_test::*;
use crate::testbook::{Book, Sheet};
use laws::TempDir;
use xlsx_ops::{TextReplace, at_text};

/// replaced applies op alone to a sheet S of rows with shared strings sst and
/// returns the sheet's text, or the refusal's code and path.
fn replaced(rows: &str, sst: &[&str], op: TextReplace) -> Result<String, (String, String)> {
    let book = Book {
        sst: Some(strings(sst)),
        sheets: vec![Sheet {
            name: "S".into(),
            rows: rows.into(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let dir = TempDir::new();
    let src = book.write(&dir, "in.xlsx").unwrap();
    law_apply(&src, &src, &[law_op(op)]).map_err(|e| {
        let e = refusal(&e).unwrap();
        (e.code.to_string(), e.path.to_string())
    })?;
    let pkg = opc::open_bytes(&file_bytes(&src), opc::default_limits()).unwrap();
    let part = pkg.part("/xl/worksheets/sheet1.xml").unwrap();
    let text = part.original_shared().unwrap().unwrap();
    Ok(text.text().unwrap().to_string())
}

/// A replacement may fill a cell to MAX_TEXT UTF-16 units and not past it.
#[test]
fn text_replace_cell_limit() {
    let rows = format!(
        r#"<row r="1"><c r="A1" t="inlineStr"><is><t>{}{}</t></is></c></row>"#,
        "a".repeat(100),
        "-".repeat(67)
    );
    let run = |with: String, occurrence: Option<u32>| {
        let op = TextReplace {
            at: at_text("S!A1"),
            select: "a".into(),
            with,
            occurrence,
            all: occurrence.is_none(),
        };
        replaced(&rows, &[], op)
    };
    let refused = || Err(("invalid_operation".to_string(), "ops[0].with".to_string()));
    // 100 times 327 units.
    let fits = "\u{1F600}".repeat((xlsx_model::MAX_TEXT as usize - 67) / 200) + "b";
    assert!(run(fits.clone(), None).unwrap().contains(&fits));
    assert_eq!(run(fits + "b", None), refused());
    assert_eq!(run("b".repeat(1 << 24), None), refused());
    let long = "b".repeat(xlsx_model::MAX_TEXT as usize);
    assert_eq!(run(long, Some(3)), refused());
}

/// A shared string that many cells show counts once per cell, and one cell
/// alone can change.
#[test]
fn text_replace_repeated_shared_string() {
    let rows = r#"<row><c t="s"><v>1</v></c></row>"#.repeat(2000);
    let long = format!("<t>{}q</t>", "x".repeat(30000));
    let run = |occurrence| {
        let op = TextReplace {
            at: at_text("sheet:S"),
            select: "q".into(),
            with: "z".into(),
            occurrence,
            all: false,
        };
        replaced(&rows, &["<t>q</t>", &long], op)
    };
    let refused = ("ambiguous".to_string(), "ops[0].select".to_string());
    assert_eq!(run(None), Err(refused));
    let x = run(Some(2000)).unwrap();
    assert!(x.matches("xz</t>").count() == 1 && x.ends_with("</worksheet>"));
}
