//! Where paragraph.replace puts new content beside the content it keeps,
//! and what stays of a wrapper that goes.
use crate::laws_replace_test::{document_markup, element, replace_op};
use crate::laws_test::{run_plan, settle_file, write_docx};
use laws::{DIRECT, TRACK, TempDir};

/// SYMBOL_RUN is a run holding one symbol, which read shows as a
/// placeholder.
const SYMBOL_RUN: &str = r#"<w:r><w:sym w:font="Wingdings" w:char="F0E0"/></w:r>"#;

/// text_run is a run of text s.
fn text_run(s: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{s}</w:t></w:r>"#)
}

/// symbol is read's markup of the n-th placeholder, a symbol, of paragraph
/// 00000002.
fn symbol(n: u32) -> String {
    format!(r#"<opaque data-ref="00000002/opaque:{n}" data-kind="symbol"></opaque>"#)
}

/// document writes a document of the paragraphs 00000001, a text, and
/// 00000002, content.
fn document(content: &str) -> (TempDir, String) {
    write_docx(&format!(
        r#"<w:p w14:paraId="00000001">{}</w:p><w:p w14:paraId="00000002">{content}</w:p>"#,
        text_run("first")
    ))
}

/// reads_as_sent replaces a paragraph of content by html, directly and as
/// a tracked change that is then accepted, and checks that read shows the
/// paragraph as html.
fn reads_as_sent(name: &str, content: &str, html: &str) {
    let (dir, src) = document(content);
    let want = format!(r#"<p id="00000002">{html}</p>"#);
    for mode in [DIRECT, TRACK] {
        let mut out = dir.file(&format!("{mode}.docx"));
        run_plan(&src, &out, mode, &replace_op("00000002", html, &[]))
            .unwrap_or_else(|e| panic!("{name} {mode}: {e}"));
        if mode == TRACK {
            let accepted = dir.file("accepted.docx");
            settle_file(&out, &accepted, true).unwrap_or_else(|e| panic!("{name}: accept: {e}"));
            out = accepted;
        }
        assert_eq!(
            element(&document_markup(&out), "00000002").as_deref(),
            Some(&*want),
            "{name} {mode}"
        );
    }
}

/// New text keeps its place in the html when the content before and after
/// it stays inside one wrapper (a smart tag or a link): it goes between
/// the two, not before or after the wrapper.
#[test]
fn order_in_wrapper() {
    const TAG: &str = r#"<w:smartTag w:element="e">"#;
    const LINK: &str = r#"<w:hyperlink w:anchor="B">"#;
    const KEEP: &str = "<w:r><w:rPr><w:b/></w:rPr><w:t>keep</w:t></w:r>";
    let (one, two) = (symbol(1), symbol(2));
    let t = text_run;
    for (name, content, html) in [
        (
            "between kept content and a placeholder",
            format!(
                "{TAG}{}{SYMBOL_RUN}{}{SYMBOL_RUN}</w:smartTag>",
                t("keep "),
                t("old ")
            ),
            format!("keep {one}new {two}"),
        ),
        (
            "after the last placeholder, before kept text",
            format!(
                "{}{TAG}{SYMBOL_RUN}{}{KEEP}</w:smartTag>{}",
                t("aa"),
                t("be "),
                t(" tail")
            ),
            format!("N1{one}N12 <b>keep</b> tail"),
        ),
        (
            "before a placeholder, after kept text",
            format!(
                "{TAG}{KEEP}{}{SYMBOL_RUN}{}</w:smartTag>",
                t(" be "),
                t("aa")
            ),
            format!("<b>keep</b> N12 {one}N1"),
        ),
        (
            "in a link in a wrapper",
            format!(
                "{}{TAG}{LINK}{SYMBOL_RUN}{}<w:r><w:br/></w:r></w:hyperlink></w:smartTag>{}",
                t("aa"),
                t("be"),
                t(" tail")
            ),
            format!(r##"N1<a href="#B">{one}N12<br></a> tail"##),
        ),
    ] {
        reads_as_sent(name, &content, &html);
    }
}
