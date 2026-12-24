//! A plan that uses a built-in style of Word the document does not define
//! (docs/contract.md, section 8.5).
use crate::damaged_packages_test::with;
use crate::laws_test::{main_xml, read_file, refusal, run_plan, settle_file, write_docx};
use laws::{DIRECT, TRACK};

const BODY: &str = r#"<w:p w14:paraId="0000000A"><w:r><w:t>one two</w:t></w:r></w:p>"#;
const W: &str = "http://schemas.openxmlformats.org/wordprocessingml/2006/main";
const STRICT: &str = "http://purl.oclc.org/ooxml/wordprocessingml/main";

/// styles is the styles part of the document at path, "" for none.
fn styles(path: &str) -> String {
    let d = docx_model::open_document(&read_file(path)).unwrap();
    let part = d.pkg.part(&d.pkg.styles_part_name());
    part.and_then(|x| x.root())
        .map_or(String::new(), |r| String::from_utf8(r.bytes()).unwrap())
}

/// apply runs one operation in mode on a document of body, with the styles
/// part styles when it is not empty.
fn apply(
    body: &str,
    styles: &str,
    mode: &str,
    op: &str,
) -> Result<(laws::TempDir, String), String> {
    let (mut dir, mut path) = write_docx(body);
    if !styles.is_empty() {
        let define = r#"[{"op":"text.format","at":"0000000A","select":"one","style":"Strong"}]"#;
        run_plan(&path, &path, DIRECT, define).unwrap();
        let part = format!(r#"<w:styles xmlns:w="{W}">{styles}</w:styles>"#);
        let (_first, styled) = with(&path, "word/styles.xml", part.as_bytes());
        let xml = main_xml(&styled).replace(r#"<w:rPr><w:rStyle w:val="Strong"/></w:rPr>"#, "");
        (dir, path) = with(&styled, "word/document.xml", xml.as_bytes());
    }
    match run_plan(&path, &path, mode, &format!("[{op}]")) {
        Ok(()) => Ok((dir, path)),
        Err(e) => {
            let d = refusal(&e).unwrap_or_else(|| panic!("{op}: {e}"));
            Err(format!("{} {}: {}", d.code, d.path, d.message))
        }
    }
}

const NORMAL: &str = r#"<w:style w:type="paragraph" w:default="1" w:styleId="Std"><w:name w:val="Normal"/></w:style>"#;

#[test]
fn added_where_a_plan_uses_it() {
    for (op, id) in [
        (
            r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<h1>New</h1>"}"#,
            "Heading1",
        ),
        (
            r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":"New","style":"ListParagraph"}"#,
            "ListParagraph",
        ),
        (
            r#"{"op":"paragraph.replace","at":"0000000A","html":"<h3>one two</h3>"}"#,
            "Heading3",
        ),
        (
            r#"{"op":"paragraph.format","at":"0000000A","style":"Heading9"}"#,
            "Heading9",
        ),
        (
            r#"{"op":"header.set","at":"section:1","html":"<h2>Head</h2>"}"#,
            "Heading2",
        ),
        (
            r#"{"op":"text.format","at":"0000000A","select":"two","style":"Emphasis"}"#,
            "Emphasis",
        ),
        (
            r#"{"op":"text.insert","at":"0000000A","position":"after","html":"<footnote>n</footnote>"}"#,
            "FootnoteText",
        ),
        (
            r#"{"op":"text.insert","at":"0000000A","position":"after","html":"<endnote>n</endnote>"}"#,
            "EndnoteReference",
        ),
    ] {
        for mode in [DIRECT, TRACK] {
            for have in ["", NORMAL] {
                let (_dir, path) =
                    apply(BODY, have, mode, op).unwrap_or_else(|e| panic!("{mode} {op}: {e}"));
                let got = styles(&path);
                let one = format!(r#"w:styleId="{id}""#);
                assert_eq!(got.matches(&one).count(), 1, "{mode} {op}: {got}");
                assert!(!got.contains("asciiTheme"), "{got}");
                if !have.is_empty() && !["Emphasis", "EndnoteReference"].contains(&id) {
                    assert!(got.contains(r#"<w:basedOn w:val="Std"/>"#), "{got}");
                }
            }
        }
    }
}

/// Using it again adds nothing, and rejecting the change leaves the text as
/// it was.
#[test]
fn added_once() {
    let op = r#"{"op":"paragraph.format","at":"0000000A","style":"Heading1"}"#;
    let (_dir, path) = apply(BODY, NORMAL, TRACK, op).unwrap();
    let before = styles(&path);
    let insert = r#"[{"op":"paragraph.insert","at":"0000000A","position":"before","html":["<h1>a</h1>","<h1>b</h1>"]}]"#;
    run_plan(&path, &path, TRACK, insert).unwrap();
    assert_eq!(styles(&path), before);
    settle_file(&path, &path, false).unwrap();
    assert!(!main_xml(&path).contains("Heading1"), "{}", main_xml(&path));
}

#[test]
fn refused_where_the_document_has_its_own() {
    let op =
        r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<h1>New</h1>"}"#;
    let own = format!(
        r#"{NORMAL}<w:style w:type="paragraph" w:styleId="Kop1"><w:name w:val="Heading 1"/></w:style>"#
    );
    let got = apply(BODY, &own, DIRECT, op).err().unwrap();
    assert!(
        got.starts_with("not_found ops[0].html") && got.contains("Kop1"),
        "{got}"
    );
    let named = BODY.replace(
        "<w:r>",
        r#"<w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r>"#,
    );
    let got = apply(&named, NORMAL, DIRECT, op).err().unwrap();
    assert!(got.starts_with("not_found ops[0].html"), "{got}");
    // The paragraph that names it keeps it, as read shows it.
    let same = r#"{"op":"paragraph.replace","at":"0000000A","html":"<h1>one 2</h1>"}"#;
    let (_dir, path) = apply(&named, NORMAL, DIRECT, same).unwrap();
    assert!(!styles(&path).contains("Heading1"));
}

/// A Strict document gets its lengths and sides in its own form.
#[test]
fn in_a_strict_document() {
    let (_dir, path) = write_docx(BODY);
    let xml = main_xml(&path).replace(W, STRICT);
    let (_dir, path) = with(&path, "word/document.xml", xml.as_bytes());
    let op = r#"[{"op":"paragraph.format","at":"0000000A","style":"IntenseQuote"}]"#;
    run_plan(&path, &path, DIRECT, op).unwrap();
    let got = styles(&path);
    assert!(
        got.contains(STRICT)
            && got.contains(r#"w:before="18pt""#)
            && got.contains(r#"w:start="43.20pt""#)
            && !got.contains("w:left="),
        "{got}"
    );
}
