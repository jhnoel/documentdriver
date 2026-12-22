//! comment.add and comment.delete on runs that hold more than text.
use crate::laws_properties_test::with_part;
use crate::laws_test::{run_plan, write_docx};
use crate::track_sequence_test::main_xml;

/// comment.delete takes only the comment's reference out of a run that
/// holds other content: text, or the reference of another comment.
#[test]
fn comment_delete_keeps_run_content() {
    let run = |id: &str| {
        format!(
            r#"<w:r><w:rPr><w:rStyle w:val="CommentReference"/></w:rPr><w:commentReference w:id="{id}"/></w:r>"#
        )
    };
    let add = r#"{"op":"comment.add","at":"0000000A","text":"c"}"#;
    let text = r#"<w:r><w:t>kept</w:t><w:commentReference w:id="0"/><w:t>too</w:t></w:r>"#;
    let both = r#"<w:r><w:commentReference w:id="0"/><w:commentReference w:id="1"/></w:r>"#;
    for (to, want) in [
        (
            text.to_string() + &run("1"),
            "<w:t>kept</w:t><w:t>too</w:t>",
        ),
        (
            both.to_string(),
            r#"<w:r><w:commentReference w:id="1"/></w:r>"#,
        ),
    ] {
        let doc = write_docx(r#"<w:p w14:paraId="0000000A"><w:r><w:t>one</w:t></w:r></w:p>"#);
        run_plan(&doc.1, &doc.1, "direct", &format!("[{add},{add}]")).unwrap();
        let x = main_xml(&doc.1)
            .replacen(&run("0"), "", 1)
            .replacen(&run("1"), &to, 1);
        with_part(&doc.1, &doc.1, "/word/document.xml", &x);
        let ops = r#"[{"op":"comment.delete","at":"comment:0"}]"#;
        run_plan(&doc.1, &doc.1, "direct", ops).unwrap();
        let x = main_xml(&doc.1);
        assert!(x.contains(want), "{x}");
        assert!(!x.contains(r#"<w:commentReference w:id="0"/>"#), "{x}");
    }
}
