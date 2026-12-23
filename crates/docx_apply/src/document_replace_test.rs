//! text.replace at "document": the text of every paragraph read shows.
use crate::boxcopies_test::two_copies;
use crate::laws_test::{main_xml, read_file, refusal, run_plan, write_docx};
use laws::{DIRECT, TRACK};

/// BODY has the word old in a paragraph (twice) and a table cell,
/// and in deleted text.
const BODY: &str = concat!(
    r#"<w:p w14:paraId="0000000A"><w:r><w:t>old and old</w:t></w:r><w:del w:id="9" w:author="B" w:date="2020-01-01T00:00:00Z"><w:r><w:delText>old</w:delText></w:r></w:del></w:p>"#,
    r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="0000000B"><w:r><w:t>old</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#,
    r#"<w:p w14:paraId="0000000C"><w:r><w:t>last</w:t></w:r></w:p>"#,
);

/// setup gives the document a header, a footnote and a comment with the word.
const SETUP: &str = r#"[
  {"op":"header.set","at":"section:1","html":"<p>old head</p>"},
  {"op":"text.insert","at":"0000000C","position":"after","html":"<footnote>old note</footnote>"},
  {"op":"comment.add","at":"0000000C","text":"old remark"}]"#;

/// replace runs text.replace of old at the document in mode, rest its other
/// fields, and is the document's file, or the refusal's "code path".
fn replace(mode: &str, rest: &str) -> Result<(laws::TempDir, String), String> {
    let (dir, path) = write_docx(BODY);
    run_plan(&path, &path, DIRECT, SETUP).unwrap();
    let op = format!(r#"[{{"op":"text.replace","at":"document",{rest}}}]"#);
    match run_plan(&path, &path, mode, &op) {
        Ok(_) => Ok((dir, path)),
        Err(e) => {
            let d = refusal(&e).unwrap_or_else(|| panic!("{rest}: {e}"));
            Err(format!("{} {}", d.code, d.path))
        }
    }
}

/// current is the text of every part of the document at path as it stands,
/// deleted text left out.
fn current(path: &str) -> String {
    let doc = docx_model::open_document(&read_file(path)).unwrap();
    let mut out = String::new();
    for part in doc.pkg.parts() {
        let Some(root) = doc.pkg.part(&part.name).and_then(|x| x.root()) else {
            continue;
        };
        root.walk(&mut |n| {
            if docx_model::is_w(n, "t") {
                out += &docx_model::text_content(n);
            }
            true
        });
    }
    out
}

/// Every match goes, in every story but the comments, and the text deleted
/// before stays.
#[test]
fn every_story() {
    for mode in [DIRECT, TRACK] {
        let (_dir, path) = replace(mode, r#""select":"old","with":"new","all":true"#).unwrap();
        let text = current(&path);
        for word in ["new head", "new note", "old remark"] {
            assert!(text.contains(word), "{mode}: no {word:?} in {text}");
        }
        assert_eq!(text.matches("old").count(), 1, "{mode}: {text}");
        assert_eq!(text.matches("new").count(), 5, "{mode}: {text}");
        let deleted = main_xml(&path).matches("old</w:delText>").count();
        assert_eq!(deleted, if mode == TRACK { 4 } else { 1 }, "{mode}");
    }
}

/// occurrence counts through the document, the body first.
#[test]
fn one_of_several() {
    let (_dir, path) = replace(DIRECT, r#""select":"old","with":"new","occurrence":3"#).unwrap();
    let xml = main_xml(&path);
    assert!(
        xml.contains("old and old") && xml.contains("<w:t>new</w:t>"),
        "{xml}"
    );
    for (rest, want) in [
        (r#""select":"old","with":"new""#, "ambiguous ops[0].select"),
        (r#""select":"none","with":"new""#, "not_found ops[0].select"),
        (
            r#""select":"old","with":"new","occurrence":6"#,
            "not_found ops[0].occurrence",
        ),
    ] {
        assert_eq!(replace(DIRECT, rest).err().as_deref(), Some(want), "{rest}");
    }
}

/// A text box stored twice changes in both copies, and counts once.
#[test]
fn both_copies_of_a_text_box() {
    let p = r#"<w:p w14:paraId="0000001A"><w:r><w:t>old</w:t></w:r></w:p>"#;
    let body = format!(
        r#"<w:p w14:paraId="0000000A">{}</w:p>"#,
        two_copies(1, p, p)
    );
    let (_dir, path) = write_docx(&body);
    let op = r#"[{"op":"text.replace","at":"document","select":"old","with":"new"}]"#;
    run_plan(&path, &path, DIRECT, op).unwrap();
    let xml = main_xml(&path);
    assert_eq!(
        (
            xml.matches("old").count(),
            xml.matches("<w:t>new</w:t>").count()
        ),
        (0, 2),
        "{xml}"
    );
}
