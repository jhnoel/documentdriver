//! Where paragraph.replace puts new content beside the content it keeps,
//! and what stays of a wrapper that goes.
use crate::laws_properties_test::part_of;
use crate::laws_replace_test::{document_markup, element, replace_op};
use crate::laws_test::{refusal, run_plan, settle_file, write_docx};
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

/// An equation sent back in the link read shows it in stays in it, with
/// the content beside it. An html that takes it out of the link does so
/// directly; as a tracked change that is refused, as for a placeholder.
#[test]
fn equation_in_link() {
    const LINKED: &str = r#"<w:hyperlink w:anchor="B"><w:r><w:t xml:space="preserve">one </w:t></w:r><m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath><w:r><w:rPr><w:b/></w:rPr><w:t xml:space="preserve"> z</w:t></w:r></w:hyperlink>"#;
    const EQUATION: &str =
        r#"<equation display="inline" data-ref="00000002/equation:1">x</equation>"#;
    let before = text_run("aa ") + LINKED;
    reads_as_sent(
        "text before changed",
        &before,
        &format!(r##"aa <a href="#B">two {EQUATION}<b> z</b></a>"##),
    );
    reads_as_sent(
        "text on both sides changed",
        &format!("{before}{}", text_run(" tail")),
        &format!(r##"aa <a href="#B">two {EQUATION}<b> y</b></a> tail"##),
    );

    let (dir, src) = document(&before);
    let out = dir.file("out.docx");
    let html = format!(r##"aa <a href="#B">one </a>{EQUATION}<b> z</b>"##);
    let op = replace_op("00000002", &html, &[]);
    run_plan(&src, &out, DIRECT, &op).unwrap();
    assert_eq!(
        element(&document_markup(&out), "00000002"),
        Some(format!(r#"<p id="00000002">{html}</p>"#))
    );
    let refused = run_plan(&src, &out, TRACK, &op).unwrap_err();
    assert_eq!(refusal(&refused).unwrap().code, "refused_in_mode");
}

/// New linked text beside content kept in a wrapper inside its link goes
/// there without a second hyperlink around it, and text that is not linked
/// goes before the link, or after it.
#[test]
fn wrapper_in_link() {
    let content = format!(
        r#"<w:hyperlink w:anchor="B"><w:smartTag w:element="e">{}{SYMBOL_RUN}{}{SYMBOL_RUN}</w:smartTag></w:hyperlink>"#,
        text_run("aa "),
        text_run("bb ")
    );
    let (one, two, three) = (symbol(1), symbol(2), symbol(3));
    reads_as_sent(
        "text in the link",
        &content,
        &format!(r##"<a href="#B">xx {one}yy {two}</a>"##),
    );
    reads_as_sent(
        "text before the link",
        &format!(
            r#"<w:smartTag w:element="f">{SYMBOL_RUN}{}{content}</w:smartTag>"#,
            text_run("cc ")
        ),
        &format!(r##"{one}zz <a href="#B">xx {two}yy {three}</a>"##),
    );
    const LINK: &str = r#"<w:hyperlink w:anchor="B">"#;
    reads_as_sent(
        "text between two links",
        &format!(
            r#"<w:smartTag w:element="f">{LINK}{SYMBOL_RUN}{}</w:hyperlink>{}{LINK}{}{SYMBOL_RUN}</w:hyperlink></w:smartTag>"#,
            text_run("old "),
            text_run("mid "),
            text_run("be ")
        ),
        &format!(r##"<a href="#B">{one}new </a>then <a href="#B">do {two}</a>"##),
    );
}

/// Text the html has out of a link, between two pieces kept in it, cuts the
/// link there, so neither the text nor a link of its own ends up inside it.
/// A cut has no tracked form, and a wrapper inside the link that holds both
/// pieces is not cut: both are refused.
#[test]
fn cuts_link() {
    const OPEN: &str = r#"<w:hyperlink w:anchor="B">"#;
    const END: &str = "</w:hyperlink>";
    let eq = |s: &str| {
        format!(
            r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>{s}</m:t></m:r></m:oMath>"#
        )
    };
    let eq_ref = |n: i64, s: &str| {
        format!(r#"<equation display="inline" data-ref="00000002/equation:{n}">{s}</equation>"#)
    };
    let tag = |s: String| format!(r#"<w:smartTag w:element="e">{s}</w:smartTag>"#);
    let (ex, ey) = (eq("x"), eq("y"));
    let (x, y, one, two) = (eq_ref(1, "x"), eq_ref(2, "y"), symbol(1), symbol(2));
    let (aa, bb) = (text_run("aa "), text_run("bb "));
    reads_as_sent(
        "before kept text",
        &format!(
            "{OPEN}{ex}{}<w:r><w:rPr><w:b/></w:rPr><w:t>keep</w:t></w:r>{END}{}",
            text_run("old "),
            text_run(" tail")
        ),
        &format!(r##"<a href="#B">{x}</a>n1 <a href="#B">l1 <b>keep</b></a> tail"##),
    );
    let equations = format!("{OPEN}{aa}{ex}{bb}{ey}{aa}{END}");
    let plain = format!(r##"<a href="#B">{x}</a>n1 <a href="#B">{y}</a>"##);
    for (content, html, direct) in [
        (
            equations.clone(),
            format!(r##"<a href="#B">{x}</a><a href="#C">lc </a><a href="#B">{y}</a>"##),
            "",
        ),
        (equations.clone(), plain.clone(), ""),
        (
            equations,
            format!(r##"<a href="#B">{x}l1 </a>n1 <a href="#B">l2 {y}</a>"##),
            "",
        ),
        (
            format!("{OPEN}{SYMBOL_RUN}{bb}{SYMBOL_RUN}{END}"),
            format!(r##"<a href="#B">{one}</a>n1 <a href="#B">{two}</a>"##),
            "",
        ),
        (
            format!("{OPEN}{ex}{ey}{SYMBOL_RUN}{END}"),
            format!(
                r##"<a href="#B">{x}</a>n1 <a href="#B">{y}</a><a href="#C">lc</a><a href="#B">{one}</a>"##
            ),
            "",
        ),
        (
            format!("{OPEN}{ex}{}{END}", tag(ey.clone())),
            plain.clone(),
            "",
        ),
        (
            format!("{OPEN}{}{END}", tag(format!("{ex}{bb}{ey}"))),
            plain,
            "operation_failed",
        ),
    ] {
        let (dir, src) = document(&content);
        let out = dir.file("out.docx");
        let op = replace_op("00000002", &html, &[]);
        let done = run_plan(&src, &out, DIRECT, &op);
        if direct.is_empty() {
            done.unwrap();
            assert_eq!(
                element(&document_markup(&out), "00000002"),
                Some(format!(r#"<p id="00000002">{html}</p>"#))
            );
        } else {
            assert_eq!(refusal(&done.unwrap_err()).unwrap().code, direct);
        }
        let refused = run_plan(&src, &out, TRACK, &op).unwrap_err();
        let want = if direct.is_empty() {
            "refused_in_mode"
        } else {
            direct
        };
        assert_eq!(refusal(&refused).unwrap().code, want, "{html}");
    }
}

/// Directly replacing a paragraph keeps the bookmark in a wrapper inside a
/// link that goes, start and end in order, also when it ends outside the
/// link.
#[test]
fn nested_markers() {
    const OPEN: &str = r#"<w:hyperlink w:anchor="B"><w:smartTag w:element="e">"#;
    const CLOSE: &str = "</w:smartTag></w:hyperlink>";
    const START: &str = r#"<w:bookmarkStart w:id="5" w:name="B"/>"#;
    const END: &str = r#"<w:bookmarkEnd w:id="5"/>"#;
    let (aa, link, zz) = (text_run("aa "), text_run("link"), text_run(" zz"));
    for content in [
        format!("{aa}{OPEN}{START}{link}{END}{CLOSE}{zz}"),
        format!("{aa}{OPEN}{START}{link}{CLOSE}{zz}{END}"),
        format!("{START}{aa}{OPEN}{link}{END}{CLOSE}{zz}"),
    ] {
        let (dir, src) = document(&content);
        let out = dir.file("out.docx");
        run_plan(&src, &out, DIRECT, &replace_op("00000002", "new text", &[])).unwrap();
        let xml = part_of(&out, "/word/document.xml");
        let (start, end) = (xml.find(START), xml.find(END));
        assert!(start.is_some() && start < end, "{content}: {xml}");
        assert!(!xml.contains("link"), "{content}: {xml}");
    }
}
