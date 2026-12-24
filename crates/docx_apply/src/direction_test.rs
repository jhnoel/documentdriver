//! A rewrite keeps the text direction read does not show.
use crate::Options;
use crate::laws_test::{main_xml, read_file, refusal, run_plan, run_text, settle_file, write_docx};
use crate::section_header_test::header_doc;
use laws::{DIRECT, TRACK};

/// plan is a plan of ops on the document at src.
fn plan(src: &str, mode: &str, ops: &str) -> String {
    let base = docx_read::source_hash(&read_file(src));
    format!(r#"{{"base":"{base}","author":"Ann","change_mode":"{mode}","ops":{ops}}}"#)
}

/// run is a run of text s with properties r_pr.
fn run(r_pr: &str, s: &str) -> String {
    let props = if r_pr.is_empty() {
        String::new()
    } else {
        format!("<w:rPr>{r_pr}</w:rPr>")
    };
    format!(r#"<w:r>{props}<w:t xml:space="preserve">{s}</w:t></w:r>"#)
}

/// joined is content without xml:space, each run joined to an equal one
/// before it (the modes split runs differently).
fn joined(content: &str) -> String {
    const END: &str = "</w:t></w:r>";
    let content = content.replace(r#" xml:space="preserve""#, "");
    let mut out = String::new();
    let mut last = "";
    for (i, piece) in content.split("<w:r>").enumerate() {
        let props = piece.split_once("<w:t>").map(|(props, _)| props);
        if i > 0 && props == Some(last) && out.ends_with(END) {
            out.truncate(out.len() - END.len());
            out += &piece[last.len() + "<w:t>".len()..];
        } else {
            if i > 0 {
                out += "<w:r>";
            }
            out += piece;
        }
        last = props.unwrap_or("-");
    }
    out
}

/// Direction rows: a run's w:rtl goes to the text that takes its place,
/// and text in w:bdo or w:dir is rewritten inside it, by paragraph.replace
/// and text.replace, and so is text text.insert places beside it, directly and as a tracked change accepted; rejected,
/// the paragraph is as it was. New text for text inside and outside a
/// wrapper in one piece is refused.
#[test]
fn direction_is_kept() {
    const RTL: &str = "<w:rtl/>";
    let bdo = |s: &str| format!(r#"<w:bdo w:val="rtl">{s}</w:bdo>"#);
    let dir = |s: &str| format!(r#"<w:dir w:val="rtl">{s}</w:dir>"#);
    let hebrew = run(RTL, "שלום עולם");
    let mixed = run("", "one ") + &run("<w:b/><w:rtl/>", "שלום") + &run("", " two");
    let part = |s: &str| run("", "a ") + &bdo(&run("", s)) + &run("", " z");
    let html = |s: &str| format!(r#"{{"op":"paragraph.replace","at":"0000000A","html":"{s}"}}"#);
    let text = |select: &str, with: &str| {
        format!(r#"{{"op":"text.replace","at":"0000000A","select":"{select}","with":"{with}"}}"#)
    };
    let insert = |position: &str, select: &str, with: &str| {
        let select = if select.is_empty() {
            String::new()
        } else {
            format!(r#""select":"{select}","#)
        };
        format!(
            r#"{{"op":"text.insert","at":"0000000A",{select}"position":"{position}","with":"{with}"}}"#
        )
    };
    let linked = format!(
        r#"<w:hyperlink w:anchor="x">{}</w:hyperlink>"#,
        bdo(&run("", "one"))
    );
    let refused = String::new();
    for (name, content, op, want) in [
        ("rtl, new text", &hebrew, html("חדש"), run(RTL, "חדש")),
        (
            "rtl, a word",
            &hebrew,
            html("<p>שלום לך</p>"),
            run(RTL, "שלום לך"),
        ),
        (
            "rtl, text added",
            &hebrew,
            html("שלום עולם more"),
            run(RTL, "שלום עולם more"),
        ),
        (
            "rtl off",
            &run(r#"<w:rtl w:val="0"/>"#, "one two"),
            html("one three"),
            run(r#"<w:rtl w:val="0"/>"#, "one three"),
        ),
        (
            "rtl of text whose bold goes",
            &mixed,
            html("pre one שלום two"),
            run("", "pre one ") + &run(RTL, "שלום") + &run("", " two"),
        ),
        (
            "rtl, text added before it",
            &mixed,
            text("שלום", "XX שלום"),
            run("", "one ") + &run("<w:b/><w:rtl/>", "XX שלום") + &run("", " two"),
        ),
        (
            "bdo, new text",
            &bdo(&run("", "one two")),
            html("new"),
            bdo(&run("", "new")),
        ),
        (
            "dir, a word",
            &dir(&run("", "one two")),
            html("one three"),
            dir(&run("", "one three")),
        ),
        (
            "bdo, text added",
            &bdo(&run("", "one two")),
            html("one two three"),
            bdo(&run("", "one two three")),
        ),
        (
            "bdo, a word in it",
            &part("one two"),
            html("a one three z"),
            part("one three"),
        ),
        (
            "bdo, all its text",
            &part("one two"),
            text("one two", "new"),
            part("new"),
        ),
        (
            "bdo, its text grown",
            &part("one"),
            text("one", "one two"),
            part("one two"),
        ),
        (
            "inserted after bdo's text",
            &part("one"),
            insert("after", "one", " two"),
            part("one two"),
        ),
        (
            "inserted before bdo's text",
            &part("one"),
            insert("before", "one", "two "),
            part("two one"),
        ),
        (
            "inserted after the text before bdo",
            &part("one"),
            insert("after", "a ", "b "),
            run("", "a b ") + &bdo(&run("", "one")) + &run("", " z"),
        ),
        (
            "inserted at the end, in dir",
            &dir(&run("", "one")),
            insert("after", "", " two"),
            dir(&run("", "one two")),
        ),
        (
            "inserted at the start, in bdo",
            &bdo(&run("", "one")),
            insert("before", "", "two "),
            bdo(&run("", "two one")),
        ),
        (
            "inserted beside bdo in a link",
            &linked,
            insert("after", "one", " two"),
            linked.clone() + &run("", " two"),
        ),
        (
            "bdo and text around it",
            &part("one"),
            html("new"),
            refused.clone(),
        ),
        (
            "bdo and text before it",
            &part("one"),
            text("a one", "new"),
            refused,
        ),
    ] {
        let paragraph = |content: &str| format!(r#"<w:p w14:paraId="0000000A">{content}</w:p>"#);
        let (files, src) = write_docx(&paragraph(content));
        for mode in [DIRECT, TRACK] {
            let mut out = files.file(&format!("{mode}.docx"));
            let done = run_plan(&src, &out, mode, &format!("[{op}]"));
            if want.is_empty() {
                let code = done.as_ref().err().and_then(refusal).map(|d| d.code);
                assert_eq!(code.as_deref(), Some("operation_failed"), "{name} {mode}");
                continue;
            }
            done.unwrap_or_else(|e| panic!("{name} {mode}: {e}"));
            if mode == TRACK {
                let settled = files.file("settled.docx");
                settle_file(&out, &settled, false).unwrap_or_else(|e| panic!("{name}: {e}"));
                let got = joined(&main_xml(&settled));
                assert!(
                    got.contains(&joined(&paragraph(content))),
                    "{name} rejected: {got}"
                );
                settle_file(&out, &settled, true).unwrap_or_else(|e| panic!("{name}: {e}"));
                out = settled;
            }
            let got = joined(&main_xml(&out));
            assert!(
                got.contains(&joined(&paragraph(&want))),
                "{name} {mode}: {got}"
            );
        }
    }
}

/// header.set with another number of paragraphs than the header has
/// writes it anew, and reports the text direction the new text lacks as a
/// new hazard, in both modes; a header that pairs with the html keeps its
/// direction, and one without any reports nothing.
#[test]
fn header_reports_lost_direction() {
    let directed = format!(
        r#"<w:p><w:pPr><w:bidi/></w:pPr>{}</w:p><w:p>{}</w:p><w:p><w:bdo w:val="rtl">{}</w:bdo></w:p>"#,
        run("<w:rtl/>", "one"),
        run("", "two"),
        run("", "three")
    );
    let plain = format!("<w:p>{}</w:p>", run("", "one"));
    let two = "<p>one</p><p>two</p>";
    for (name, header, html, want) in [
        (
            "another number",
            &directed,
            two,
            Some(": paragraph 1 (w:bidi, w:rtl), paragraph 3 (w:bdo)"),
        ),
        (
            "the same number",
            &directed,
            "<p>one</p><p>two</p><p>new</p>",
            None,
        ),
        ("no direction", &plain, two, None),
    ] {
        let (_files, src) = header_doc("default", header, "");
        for mode in [DIRECT, TRACK] {
            let ops = format!(r#"[{{"op":"header.set","at":"section:1","html":"{html}"}}]"#);
            let r = run_text(&src, &plan(&src, mode, &ops), Options::default()).unwrap();
            let got: Vec<_> = r
                .hazards
                .iter()
                .map(|h| (h.kind.as_str(), h.at.as_str(), h.new))
                .collect();
            let hazard = ("lost_direction", "/word/header1.xml", true);
            assert_eq!(got, vec![hazard; want.iter().len()], "{name} {mode}");
            if let Some(want) = want {
                assert!(
                    r.hazards[0].detail.ends_with(want),
                    "{name} {mode}: {got:?}"
                );
            }
        }
    }
}
