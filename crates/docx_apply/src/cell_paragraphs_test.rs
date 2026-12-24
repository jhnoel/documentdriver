//! paragraph.delete in a table cell, which keeps at least one paragraph.
use crate::laws_delete_test::delete_op;
use crate::laws_test::{joined_suite, main_xml, refusal, run_plan, write_docx};
use laws::{DIRECT, TRACK};

/// BODY is a table of a cell with two paragraphs, one with a paragraph, and
/// one with a paragraph and an empty one.
const BODY: &str = concat!(
    r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr>"#,
    r#"<w:tc><w:p w14:paraId="0000000A"><w:r><w:t>one</w:t></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:t>two</w:t></w:r></w:p></w:tc>"#,
    r#"<w:tc><w:p w14:paraId="0000000C"><w:r><w:t>only</w:t></w:r></w:p></w:tc>"#,
    r#"<w:tc><w:p w14:paraId="0000000D"><w:r><w:t>text</w:t></w:r></w:p><w:p w14:paraId="0000000E"/></w:tc>"#,
    r#"</w:tr></w:tbl><w:p w14:paraId="0000000F"/>"#,
);

/// One paragraph of several goes; the last one left in a cell does not,
/// whether one operation names them all or each has its own.
#[test]
fn a_cell_keeps_a_paragraph() {
    let (dir, src) = write_docx(BODY);
    let out = dir.file("out.docx");
    let refused = |at: &str| Err(format!("operation_failed {at}"));
    for mode in [DIRECT, TRACK] {
        for (each, want) in [
            (vec!["0000000A"], Ok(())),
            (vec!["0000000B"], Ok(())),
            (vec!["0000000D"], Ok(())),
            (vec!["0000000E"], Ok(())),
            (vec!["0000000C"], refused("ops[0].at[0]")),
            (vec!["0000000A", "0000000B"], refused("ops[1].at[0]")),
            (vec!["0000000B", "0000000A"], refused("ops[1].at[0]")),
            (vec!["0000000D", "0000000E"], refused("ops[1].at[0]")),
            (vec!["0000000E", "0000000D"], refused("ops[1].at[0]")),
            (vec![r#"0000000A","0000000B"#], refused("ops[0].at[0]")),
        ] {
            let ops: Vec<String> = each
                .iter()
                .map(|id| format!(r#"{{"op":"paragraph.delete","at":["{id}"]}}"#))
                .collect();
            let got = run_plan(&src, &out, mode, &format!("[{}]", ops.join(","))).map_err(|e| {
                let d = refusal(&e).unwrap_or_else(|| panic!("{each:?}: {e}"));
                format!("{} {}", d.code, d.path)
            });
            assert_eq!(got, want, "{mode} {each:?}");
        }
    }
    run_plan(&src, &out, DIRECT, &delete_op(&["0000000B".to_string()])).unwrap();
    let xml = main_xml(&out);
    assert!(xml.contains("one") && !xml.contains("two"), "{xml}");
}

/// The change-mode law of a deletion in a cell.
#[test]
fn delete_in_a_cell_laws() {
    let (_dir, src) = write_docx(BODY);
    for id in ["0000000A", "0000000B", "0000000D", "0000000E"] {
        joined_suite(
            format!("paragraph.delete {id}"),
            delete_op(&[id.to_string()]),
        )
        .check(&src);
    }
}
