//! What text.insert and comment.add put beside a complex field.
use crate::laws_test::{run_plan, write_docx};
use crate::track_sequence_test::main_xml;

/// field_runs is a complex field with instruction instr and result (runs).
fn field_runs(instr: &str, result: &str) -> String {
    let mark = |kind| format!(r#"<w:r><w:fldChar w:fldCharType="{kind}"/></w:r>"#);
    format!(
        "{}<w:r><w:instrText>{instr}</w:instrText></w:r>{}{result}{}",
        mark("begin"),
        mark("separate"),
        mark("end")
    )
}

/// run is a run of text.
fn run(text: &str) -> String {
    format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// layout is the text of the file at path with its complex fields as
/// {result}, and a comment's range as [text] with * for its reference.
fn layout(path: &str) -> String {
    let x = main_xml(path);
    let mut out = String::new();
    let mut instruction = false;
    for part in x.split('<').skip(1) {
        let (tag, text) = part.split_once('>').unwrap();
        let name = tag.split([' ', '/']).find(|s| !s.is_empty()).unwrap();
        if name == "w:instrText" {
            instruction = !tag.starts_with('/');
        }
        out += match name {
            "w:fldChar" if tag.contains("begin") => "{",
            "w:fldChar" if tag.contains("end") => "}",
            "w:commentRangeStart" => "[",
            "w:commentRangeEnd" => "]",
            "w:commentReference" => "*",
            _ => "",
        };
        if !instruction {
            out += text;
        }
    }
    out
}

/// applied is the layout of a paragraph with content after ops in mode.
fn applied(content: &str, mode: &str, ops: &str) -> String {
    let doc = write_docx(&format!(r#"<w:p w14:paraId="0000000A">{content}</w:p>"#));
    run_plan(&doc.1, &doc.1, mode, ops).unwrap_or_else(|e| panic!("{mode} {ops}: {e}"));
    layout(&doc.1)
}

/// text.insert at the edge of a complex field's result puts the text
/// outside the field, in both modes; text.replace of result text, and an
/// insertion within it, stay in the result.
#[test]
fn insert_beside_field() {
    let page = field_runs("PAGE", &run("5"));
    let one_run = r#"<w:r><w:fldChar w:fldCharType="begin"/><w:instrText>PAGE</w:instrText><w:fldChar w:fldCharType="separate"/><w:t>5</w:t><w:fldChar w:fldCharType="end"/></w:r>"#;
    let link = |content: &str| format!(r#"<w:hyperlink w:anchor="b">{content}</w:hyperlink>"#);
    let insert = |rest: &str| format!(r#"[{{"op":"text.insert","at":"0000000A",{rest}}}]"#);
    let after = &insert(r#""position":"after","with":"Z""#);
    let before = &insert(r#""position":"before","with":"Z""#);
    let after5 = &insert(r#""select":"5","position":"after","with":"Z""#);
    for (content, ops, want) in [
        (run("a ") + &page, after, "a {5}Z"),
        (page.clone() + &run(" b"), before, "Z{5} b"),
        (
            page.clone() + &run("b"),
            &insert(r#""select":"b","position":"before","with":"Z""#),
            "{5}Zb",
        ),
        (page.clone() + &run("b"), after5, "{5}Zb"),
        (run("a ") + one_run, after, "a {5}Z"),
        (one_run.to_string(), before, "Z{5}"),
        (field_runs("REF o", &(run("x ") + &page)), after, "{x {5}}Z"),
        (field_runs("REF o", &page), before, "Z{{5}}"),
        (
            page.clone() + &field_runs("PAGE", &run("6")),
            after5,
            "{5}Z{6}",
        ),
        (
            field_runs(
                &format!("IF</w:instrText></w:r>{page}<w:r><w:instrText>"),
                &run("r"),
            ),
            after,
            "{{5}r}Z",
        ),
        (field_runs("REF o", &link(&run("r"))), after, "{r}Z"),
        (link(&(run("T") + &page)), after, "T{5}Z"),
        (
            run("r") + r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            after,
            "r}Z",
        ),
        (
            run("a ") + &page,
            &insert(r#""position":"after","html":"Z""#),
            "a {5}Z",
        ),
        (field_runs("PAGE", &run("56")), after5, "{5Z6}"),
        (
            page.clone(),
            &r#"[{"op":"text.replace","at":"0000000A","select":"5","with":"5 Z"}]"#.to_string(),
            "{5 Z}",
        ),
    ] {
        for mode in ["track", "direct"] {
            assert_eq!(applied(&content, mode, ops), want, "{mode} {ops} {content}");
        }
    }
}

/// A comment whose range begins and ends with a field's result covers the
/// whole field, its reference after it; one on a part of the result stays
/// in it.
#[test]
fn comment_beside_field() {
    let field = field_runs("PAGE", &run("56"));
    for (content, sel, want) in [
        (run("a ") + &field, "", "[a {56}]*"),
        (field.clone() + &run(" b"), "", "[{56} b]*"),
        (run("a ") + &field, r#""select":"56","#, "a [{56}]*"),
        (run("a ") + &field, r#""select":"6","#, "a {5[6]*}"),
        (
            run("r") + r#"<w:r><w:fldChar w:fldCharType="end"/></w:r>"#,
            "",
            "[r]*}",
        ),
    ] {
        let ops = format!(r#"[{{"op":"comment.add","at":"0000000A",{sel}"text":"c"}}]"#);
        assert_eq!(applied(&content, "direct", &ops), want, "{ops} {content}");
    }
}
