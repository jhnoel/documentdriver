//! Direct formatting read leaves out because the text has it anyway
//! (docx_view::redundant): it is no change to send the markup back, and a
//! change of what the text stands on is a change of what read shows.
use crate::laws_test::{main_xml, read_file, run_plan, write_docx};
use laws::{DIRECT, TRACK};

/// BLACK is a run in Word's way: automatic text said to be black, its font size
/// that of the style.
const BLACK: &str = r#"<w:rPr><w:color w:val="000000"/><w:sz w:val="22"/></w:rPr>"#;

/// styled is a document of body whose styles give text 11 points.
fn styled(body: &str) -> (laws::TempDir, String) {
    let (dir, path) = write_docx(body);
    let setup = r#"{"change_mode":"direct","styles":[{"id":"S","css":"font-size:11pt;"}],"ops":[
        {"op":"paragraph.format","at":"0000000A","style":"S"}]}"#;
    let (plan, errs) = docx_ops::parse_plan(setup.as_bytes());
    assert!(errs.is_empty(), "{:?}", errs.first().map(|e| &e.message));
    let mut plan = plan.unwrap();
    plan.base.0 = docx_read::source_hash(&read_file(&path));
    let opt = crate::Options {
        commit: true,
        ..Default::default()
    };
    let res = crate::run(&path, plan, &opt).unwrap();
    assert_eq!(res.outcome, crate::COMMITTED, "{:?}", res.diagnostic);
    (dir, path)
}

/// markup is what read shows of paragraph 0000000A.
fn markup(path: &str) -> String {
    let res = docx_read::read(&read_file(path), "document", "", &Default::default()).unwrap();
    let markup = res.value.get("markup").and_then(|m| m.as_str()).unwrap();
    let from = markup.find(r#"<p id="0000000A""#).unwrap();
    let to = from + markup[from..].find("</p>").unwrap() + 4;
    markup[from..to].to_string()
}

#[test]
fn markup_sent_back_changes_nothing() {
    let (_dir, path) = styled(&format!(
        r#"<w:p w14:paraId="0000000A"><w:r>{BLACK}<w:t xml:space="preserve">one two </w:t></w:r><w:r>{BLACK}<w:t>three</w:t></w:r></w:p>"#
    ));
    let shown = markup(&path);
    assert_eq!(
        shown,
        r#"<p id="0000000A" data-style="S">one two three</p>"#
    );
    let replace = |html: &str| {
        let html = gostd::strconv::quote(html);
        format!(r#"[{{"op":"paragraph.replace","at":"0000000A","html":{html}}}]"#)
    };
    for mode in [DIRECT, TRACK] {
        let dst = format!("{path}.{mode}.docx");
        run_plan(&path, &dst, mode, &replace(&shown)).unwrap();
        assert_eq!(read_file(&dst), read_file(&path), "{mode}");
        // New text has the formatting of the run at its place, whole.
        run_plan(&path, &dst, mode, &replace("one 2 three")).unwrap();
        let xml = main_xml(&dst);
        let runs = xml.matches("<w:r>").count();
        let black = xml.matches(&format!("<w:r>{BLACK}")).count();
        assert!(xml.contains('2') && runs > 1, "{mode}: {xml}");
        assert_eq!(black, runs, "{mode}: {xml}");
    }
}

#[test]
fn shading_a_cell_shows_its_black_text() {
    let (_dir, path) = styled(&format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/></w:tblGrid><w:tr><w:tc><w:p w14:paraId="0000000A"><w:r>{BLACK}<w:t>x</w:t></w:r></w:p></w:tc></w:tr></w:tbl><w:p w14:paraId="0000000B"/>"#
    ));
    assert!(!markup(&path).contains("color"));
    // run_plan also checks that the change of the paragraph is listed.
    let op = r##"[{"op":"cell.format","at":"table:1/row:1/cell:1","fill":"#1F3864"}]"##;
    run_plan(&path, &path, DIRECT, op).unwrap();
    assert!(
        markup(&path).contains("color:#000000;"),
        "{}",
        markup(&path)
    );
}
