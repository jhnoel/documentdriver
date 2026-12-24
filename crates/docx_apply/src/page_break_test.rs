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

/// The html of a paragraph states it as break-before, or by the older name;
/// what the paragraph has stays as it is stored.
#[test]
fn in_html() {
    let (dir, src) = write_docx(BODY);
    let out = dir.file("out.docx");
    let (on, off) = (
        "<w:pPr><w:pageBreakBefore/></w:pPr>",
        r#"<w:pPr><w:pageBreakBefore w:val="0"/></w:pPr>"#,
    );
    for (id, css, want) in [
        ("0000000A", "break-before:page", on),
        ("0000000A", "break-before:auto", off),
        ("0000000A", "page-break-before:always", on),
        ("0000000A", "page-break-before:auto", off),
        (
            "0000000B",
            "break-before:page",
            r#"<w:pPr><w:pageBreakBefore w:val="true"/></w:pPr>"#,
        ),
        ("0000000B", "break-before:auto", off),
        ("0000000C", "break-before:page", on),
    ] {
        let op = format!(
            r#"[{{"op":"paragraph.replace","at":"{id}","html":"<p style=\"{css}\">x</p>"}}]"#
        );
        run_plan(&src, &out, DIRECT, &op).unwrap();
        let xml = main_xml(&out);
        let start = format!(r#"<w:p w14:paraId="{id}">{want}"#);
        assert!(xml.contains(&start), "{id} {css}: {xml}");
    }
    let insert = r#"[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<p style=\"break-before:page\">x</p>"}]"#;
    run_plan(&src, &out, DIRECT, insert).unwrap();
    assert_eq!(main_xml(&out).matches("<w:pageBreakBefore/>").count(), 1);
    let bad = r#"[{"op":"paragraph.insert","at":"0000000A","position":"after","html":"<p style=\"break-before:column\">x</p>"}]"#;
    let err = run_plan(&src, &out, DIRECT, bad).unwrap_err().to_string();
    assert!(err.contains("break-before must be page or auto"), "{err}");
}

/// Read's markup sent back changes nothing, whatever form a paragraph
/// stores its page break in; html that leaves break-before out removes the
/// paragraph's own.
#[test]
fn read_and_sent_back() {
    let (dir, src) = write_docx(BODY);
    let out = dir.file("out.docx");
    let replace = |id: &str, css: &str| {
        format!(r#"[{{"op":"paragraph.replace","at":"{id}","html":"<p id=\"{id}\"{css}></p>"}}]"#)
    };
    let b = read_file(&src);
    let res = docx_read::read(&b, "document", "", &docx_read::Options::default()).unwrap();
    let markup = res.object()["markup"].as_str().unwrap().to_string();
    for (id, css) in [
        ("0000000A", ""),
        ("0000000B", r#" style="break-before:page;""#),
        ("0000000C", r#" style="break-before:auto;""#),
    ] {
        assert!(
            markup.contains(&format!(r#"<p id="{id}"{css}>"#)),
            "{markup}"
        );
        run_plan(&src, &out, DIRECT, &replace(id, &css.replace('"', "\\\""))).unwrap();
        assert_eq!(read_file(&out), b, "{id} sent back");
        run_plan(&src, &out, DIRECT, &replace(id, "")).unwrap();
        let left = main_xml(&out).matches("pageBreakBefore").count();
        assert_eq!(left, if id == "0000000A" { 2 } else { 1 }, "{id} left out");
    }
}
