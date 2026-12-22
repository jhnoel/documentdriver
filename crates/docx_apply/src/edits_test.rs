//! What single operations write or refuse, on small documents made for the
//! purpose.
use crate::laws_test::{main_xml, refusal, run_plan, write_docx};
use laws::{DIRECT, TempDir};

/// after commits ops (a JSON array) in mode on a new document holding body,
/// and returns it.
fn after(body: &str, mode: &str, ops: &str) -> gostd::Result<(TempDir, String)> {
    let doc = write_docx(body);
    run_plan(&doc.1, &doc.1, mode, ops)?;
    Ok(doc)
}

/// cell.split refuses a cell over more columns than a table may have, or of
/// more grid cells than one split writes.
#[test]
fn cell_split_limits() {
    let table = |span: i32, rows: usize| {
        let row = |merge: &str| {
            format!(
                r#"<w:tr><w:tc><w:tcPr><w:gridSpan w:val="{span}"/>{merge}</w:tcPr><w:p/></w:tc></w:tr>"#
            )
        };
        let merged = r#"<w:vMerge w:val="restart"/>"#;
        format!(
            "<w:tbl><w:tblPr/><w:tblGrid/>{}{}</w:tbl><w:p/>",
            row(if rows > 1 { merged } else { "" }),
            row("<w:vMerge/>").repeat(rows - 1)
        )
    };
    let split = |body: String| {
        after(
            &body,
            DIRECT,
            r#"[{"op":"cell.split","at":"table:1/row:1/cell:1"}]"#,
        )
    };
    for (body, message) in [
        (
            table(1001, 1),
            "the table would have more than 1000 columns",
        ),
        (
            table(1000, 101),
            "table:1/row:1/cell:1 would split into more than 100000 cells",
        ),
    ] {
        let d = refusal(&split(body).err().expect("a refusal")).expect("a refusal");
        assert_eq!(
            (&*d.code, &*d.path, &*d.message),
            ("operation_failed", "ops[0].at", message)
        );
    }
    let (_dir, path) = split(table(1000, 1)).unwrap();
    assert_eq!(main_xml(&path).matches("<w:tc>").count(), 1000);
}
