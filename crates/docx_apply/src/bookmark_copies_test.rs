//! Bookmarks stored twice, and bookmark names with a quote.
use crate::laws_test::{run_plan, write_docx};
use crate::track_sequence_test::main_xml;

/// boxed_bookmark is a paragraph with a text box stored twice, as an
/// mc:Choice and its mc:Fallback, bookmark "box" in each copy, and a
/// paragraph after it.
fn boxed_bookmark() -> String {
    let text = r#"<w:p><w:bookmarkStart w:id="5" w:name="box"/><w:r><w:t>in</w:t></w:r><w:bookmarkEnd w:id="5"/></w:p>"#;
    format!(
        r#"<w:p w14:paraId="0000000A"><w:r><mc:AlternateContent xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:wps="http://schemas.microsoft.com/office/word/2010/wordprocessingShape"><mc:Choice Requires="wps"><w:pict><w:txbxContent>{text}</w:txbxContent></w:pict></mc:Choice><mc:Fallback><w:pict><w:txbxContent>{text}</w:txbxContent></w:pict></mc:Fallback></mc:AlternateContent></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:t>after</w:t></w:r></w:p>"#
    )
}

/// A bookmark of a text box is one bookmark with its copy in the
/// mc:Fallback: delete and move take both, rename names both, also with
/// another case of the name it has.
#[test]
fn bookmark_copies() {
    for (op, old, renamed, ends) in [
        (r#"{"op":"bookmark.delete","at":"bookmark:box"}"#, 0, 0, 0),
        (
            r#"{"op":"bookmark.move","at":"bookmark:box","to":"0000000B"}"#,
            1,
            0,
            1,
        ),
        (
            r#"{"op":"bookmark.rename","at":"bookmark:box","name":"Box"}"#,
            0,
            2,
            2,
        ),
    ] {
        let doc = write_docx(&boxed_bookmark());
        run_plan(&doc.1, &doc.1, "direct", &format!("[{op}]")).unwrap();
        let x = main_xml(&doc.1);
        let count = |mark: &str| x.matches(mark).count();
        let got = (
            count(r#"w:name="box""#),
            count(r#"w:name="Box""#),
            count("<w:bookmarkEnd "),
        );
        assert_eq!(got, (old, renamed, ends), "{op}: {x}");
    }
}

/// bookmark.move keeps a name that holds a quote.
#[test]
fn bookmark_name_quotes() {
    let doc = write_docx(
        r#"<w:p w14:paraId="0000000A"><w:bookmarkStart w:id="1" w:name="a&quot;b"/><w:r><w:t>x</w:t></w:r><w:bookmarkEnd w:id="1"/></w:p><w:p w14:paraId="0000000B"><w:r><w:t>y</w:t></w:r></w:p>"#,
    );
    let ops = r#"[{"op":"bookmark.move","at":"bookmark:a\"b","to":"0000000B"}]"#;
    run_plan(&doc.1, &doc.1, "direct", ops).unwrap();
    let x = main_xml(&doc.1);
    let want = r#"<w:p w14:paraId="0000000B"><w:bookmarkStart w:id="1" w:name="a&quot;b"/>"#;
    assert!(x.contains(want), "{x}");
}
