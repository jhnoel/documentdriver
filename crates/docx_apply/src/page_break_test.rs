//! paragraph.format page_break_before.
use crate::laws_test::{main_xml, mode_suite, read_file, run_plan, write_docx};
use laws::{DIRECT, ModeClass, TRACK};

/// BODY has a paragraph without the property and one that states it in each
/// form the format has.
const BODY: &str = concat!(
    r#"<w:p w14:paraId="0000000A"/>"#,
    r#"<w:p w14:paraId="0000000B"><w:pPr><w:pageBreakBefore w:val="true"/></w:pPr></w:p>"#,
    r#"<w:p w14:paraId="0000000C"><w:pPr><w:pageBreakBefore w:val="off"/></w:pPr></w:p>"#,
);

/// op is paragraph.format of the paragraph id with rest.
fn op(id: &str, rest: &str) -> String {
    format!(r#"[{{"op":"paragraph.format","at":"{id}",{rest}}}]"#)
}

/// It is written, turned off and cleared; the value a paragraph has changes
/// nothing.
#[test]
fn set_and_clear() {
    const CLEAR: &str = r#""clear":["page_break_before"]"#;
    let (dir, src) = write_docx(BODY);
    let out = dir.file("out.docx");
    let (on, off) = (
        r#""page_break_before":true"#,
        r#""page_break_before":false"#,
    );
    for (id, rest, want) in [
        ("0000000A", on, Some("<w:pPr><w:pageBreakBefore/></w:pPr>")),
        (
            "0000000A",
            off,
            Some(r#"<w:pPr><w:pageBreakBefore w:val="0"/></w:pPr>"#),
        ),
        ("0000000A", CLEAR, None),
        ("0000000B", on, None),
        (
            "0000000B",
            off,
            Some(r#"<w:pPr><w:pageBreakBefore w:val="0"/></w:pPr>"#),
        ),
        ("0000000C", off, None),
        ("0000000C", on, Some("<w:pPr><w:pageBreakBefore/></w:pPr>")),
    ] {
        run_plan(&src, &out, DIRECT, &op(id, rest)).unwrap();
        let xml = main_xml(&out);
        match want {
            Some(want) => assert!(
                xml.contains(&format!(r#"<w:p w14:paraId="{id}">{want}"#)),
                "{id} {rest}: {xml}"
            ),
            None => assert_eq!(read_file(&out), read_file(&src), "{id} {rest}"),
        }
    }
    run_plan(&src, &out, DIRECT, &op("0000000B", CLEAR)).unwrap();
    assert!(!main_xml(&out).contains(r#"w:val="true""#));
    run_plan(&src, &out, TRACK, &op("0000000B", CLEAR)).unwrap();
    assert!(main_xml(&out).contains("<w:pPrChange "));
}

/// The change-mode law.
#[test]
fn mode_laws() {
    let (_dir, src) = write_docx(BODY);
    for on in [true, false] {
        let ops = op("0000000A", &format!(r#""page_break_before":{on}"#));
        mode_suite(
            format!("page_break_before {on}"),
            ModeClass::AcceptAuthored,
            ops,
        )
        .check(&src);
    }
}
