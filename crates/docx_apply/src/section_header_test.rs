//! section.set_layout, header.set and header.delete beside what the
//! document already stores.
use crate::laws_test::{LAW_AUTHOR, refusal, run_plan, write_docx};
use laws::{DIRECT, TRACK, TempDir};

/// refused is the refusal of the operation ops run in mode on the
/// document at path ("code path"), or nothing.
fn refused(path: &str, mode: &str, ops: &str) -> String {
    match run_plan(path, path, mode, &format!("[{ops}]")) {
        Ok(()) => String::new(),
        Err(e) => {
            let d = refusal(&e).unwrap_or_else(|| panic!("{ops}: {e}"));
            format!("{} {}", d.code, d.path)
        }
    }
}

/// part is the member name of the document at path.
fn part(path: &str, name: &str) -> String {
    let pkg = opc::open(path).unwrap();
    String::from_utf8(pkg.part(name).unwrap().bytes().unwrap().to_vec()).unwrap()
}

/// A width and height are written as the plan gives them, whatever
/// orientation the section stores; a page size or an orientation turns
/// the page.
#[test]
fn set_layout_axes() {
    let letter = r#"<w:pgSz w:w="12240" w:h="15840"/>"#;
    let wide = r#"<w:pgSz w:w="15840" w:h="12240" w:orient="landscape"/>"#;
    for (stored, fields, want) in [
        (
            letter,
            r#""width":792,"height":612"#,
            r#"<w:pgSz w:w="15840" w:h="12240"/>"#,
        ),
        (
            letter,
            r#""width":400,"height":600"#,
            r#"<w:pgSz w:w="8000" w:h="12000"/>"#,
        ),
        (
            wide,
            r#""width":400,"height":600"#,
            r#"<w:pgSz w:w="8000" w:h="12000" w:orient="landscape"/>"#,
        ),
        (
            letter,
            r#""width":400,"height":600,"orientation":"landscape""#,
            r#"<w:pgSz w:w="12000" w:h="8000" w:orient="landscape"/>"#,
        ),
        (letter, r#""orientation":"landscape""#, wide),
        (
            wide,
            r#""page_size":"a4""#,
            r#"<w:pgSz w:w="16838" w:h="11906" w:orient="landscape"/>"#,
        ),
    ] {
        for mode in [TRACK, DIRECT] {
            let (_dir, path) = write_docx(&format!(
                r#"<w:p w14:paraId="0000000A"><w:pPr><w:sectPr>{stored}</w:sectPr></w:pPr></w:p>"#
            ));
            let op = format!(r#"{{"op":"section.set_layout","at":"section:0000000A",{fields}}}"#);
            assert_eq!(refused(&path, mode, &op), "", "{mode} {fields}");
            let got = part(&path, "/word/document.xml");
            assert!(got.contains(want), "{mode} {fields}: no {want} in\n{got}");
        }
    }
}
