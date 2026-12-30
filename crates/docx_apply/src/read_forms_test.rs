//! Markup as read shows it by default, without addresses and layout, sent
//! back in a plan.
use crate::laws_test::{main_xml, read_file, refusal, run_plan, write_docx};
use crate::section_header_test::{header_doc, part};
use laws::{DIRECT, TRACK};

/// SPACED is a paragraph with layout and with an indent.
const SPACED: &str = r#"<w:p w14:paraId="0000000A"><w:pPr><w:spacing w:before="240" w:after="120" w:line="360" w:lineRule="auto"/><w:ind w:left="720" w:right="360"/></w:pPr><w:r><w:t>one two three</w:t></w:r></w:p>"#;

/// replace is a plan that gives paragraph 0000000A html.
fn replace(html: &str) -> String {
    let html = gostd::strconv::quote(html);
    format!(r#"[{{"op":"paragraph.replace","at":"0000000A","html":{html}}}]"#)
}

/// Layout html does not state stays, in both modes; an indent, which read
/// shows, goes when it is left out, and layout html states is written.
#[test]
fn layout_left_out_stays() {
    let (_dir, src) = write_docx(SPACED);
    let shown = r#"<p style="margin-left:36pt;">one two three</p>"#;
    let spacing = r#"<w:spacing w:before="240" w:after="120" w:line="360" w:lineRule="auto"/>"#;
    let dst = format!("{src}.out.docx");
    for mode in [DIRECT, TRACK] {
        run_plan(&src, &dst, mode, &replace(shown)).unwrap();
        assert_eq!(read_file(&dst), read_file(&src), "{mode}");
        run_plan(&src, &dst, mode, &replace(&shown.replace("two", "2"))).unwrap();
        let xml = main_xml(&dst);
        assert!(
            xml.contains(spacing) && !xml.contains("pPrChange"),
            "{mode}: {xml}"
        );
    }
    run_plan(&src, &dst, DIRECT, &replace("<p>one</p>")).unwrap();
    let xml = main_xml(&dst);
    assert!(
        xml.contains(spacing) && xml.contains(r#"<w:ind w:right="360"/>"#),
        "{xml}"
    );
    let less = r#"<p style="margin-left:36pt;margin-top:6pt;">one two three</p>"#;
    run_plan(&src, &dst, DIRECT, &replace(less)).unwrap();
    let xml = main_xml(&dst);
    assert!(xml.contains(r#"w:before="120" w:after="120""#), "{xml}");
}

/// A header with a table is taken back as each read shows it; a table that
/// is changed is refused.
#[test]
fn header_with_a_table() {
    let table = r#"<w:tbl><w:tblPr><w:tblW w:w="4000" w:type="dxa"/></w:tblPr><w:tblGrid><w:gridCol w:w="4000"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="4000" w:type="dxa"/></w:tcPr><w:p w14:paraId="0000AAA1"><w:r><w:t>cell</w:t></w:r></w:p></w:tc></w:tr></w:tbl>"#;
    let text = r#"<w:p w14:paraId="0000AAA2"><w:pPr><w:spacing w:after="120"/></w:pPr><w:r><w:t>old</w:t></w:r></w:p>"#;
    let (_dir, src) = header_doc("default", &format!("{table}{text}"), "");
    let res = docx_read::read(&read_file(&src), "document", "", &Default::default()).unwrap();
    let markup = res.value.get("markup").and_then(|m| m.as_str()).unwrap();
    let (_, story) = markup.split_once("<header>\n").unwrap();
    let (full, _) = story.split_once("</header>").unwrap();
    let bare = docx_view::without_ids(full);
    let shown = docx_view::without_layout(&bare).unwrap();
    assert!(
        !shown.contains(" id=") && !shown.contains("style="),
        "{shown}"
    );
    let set = |html: &str| {
        let html = gostd::strconv::quote(html);
        format!(r#"[{{"op":"header.set","at":"section:final","html":{html}}}]"#)
    };
    let dst = format!("{src}.out.docx");
    for html in [full, &bare, &shown] {
        run_plan(&src, &dst, DIRECT, &set(html)).unwrap_or_else(|e| panic!("{html}: {e}"));
        assert_eq!(read_file(&dst), read_file(&src), "{html}");
        let new = html.replace("old", "new");
        run_plan(&src, &dst, DIRECT, &set(&new)).unwrap_or_else(|e| panic!("{html}: {e}"));
        let xml = part(&dst, "/word/header1.xml");
        assert_eq!(xml, part(&src, "/word/header1.xml").replace("old", "new"));
    }
    let err = run_plan(&src, &dst, DIRECT, &set(&shown.replace("cell", "x"))).unwrap_err();
    assert_eq!(refusal(&err).unwrap().path, "ops[0].html");
}

/// An even header needs a setting: a settings part that the document does
/// not name is an unreadable target, not a fault of the program.
#[test]
fn even_header_beside_an_unrelated_settings_part() {
    let settings =
        r#"<w:settings xmlns:w="http://schemas.openxmlformats.org/wordprocessingml/2006/main"/>"#;
    let (_dir, src) = header_doc("default", "<w:p/>", settings);
    let rels = part(&src, "/word/_rels/document.xml.rels");
    let unnamed = rels.replace("relationships/settings", "relationships/other");
    assert_ne!(rels, unnamed);
    let names = [
        "[Content_Types].xml",
        "_rels/.rels",
        "word/document.xml",
        "word/header1.xml",
        "word/settings.xml",
    ];
    let mut members: Vec<opc::ZipMember> = names
        .iter()
        .map(|name| opc::ZipMember {
            name: (*name).into(),
            body: part(&src, &format!("/{name}")),
        })
        .collect();
    members.push(opc::ZipMember {
        name: "word/_rels/document.xml.rels".into(),
        body: unnamed,
    });
    std::fs::write(&src, opc::build_zip(&members).unwrap()).unwrap();
    let set = r#"[{"op":"header.set","at":"section:final","kind":"even","html":"<p>x</p>"}]"#;
    let err = run_plan(&src, &format!("{src}.out.docx"), DIRECT, set).unwrap_err();
    let refused = refusal(&err).unwrap();
    assert_eq!(
        (refused.code.as_str(), refused.path.as_str()),
        ("unreadable_target", "ops[0]")
    );
}
