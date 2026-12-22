//! text.insert's html and the character of an object.
use crate::laws_test::{refusal, run_plan, write_docx};

/// text.insert refuses html whose text holds U+FFFC, the character of an
/// equation or other object.
#[test]
fn insert_html_object_character() {
    let doc = write_docx(r#"<w:p w14:paraId="0000000A"><w:r><w:t>x</w:t></w:r></w:p>"#);
    let ops = r#"[{"op":"text.insert","at":"0000000A","position":"after","html":"a\ufffcb"}]"#;
    let err = run_plan(&doc.1, &doc.1, "direct", ops).unwrap_err();
    let d = refusal(&err).unwrap();
    assert_eq!((&*d.code, &*d.path), ("operation_failed", "ops[0].html"));
}
