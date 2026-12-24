//! Where text operations put new text among the ends of comments and
//! bookmarks at its place (docs/contract.md, insertion points and ranges).
use crate::laws_test::{main_xml, run_plan, write_docx};
use laws::{DIRECT, TRACK};

/// shown is paragraph 0000000A of content after op in mode: its text, `<id`
/// and `id>` where the range id starts and ends, `*` a comment's mark.
fn shown(content: &str, mode: &str, op: &str) -> String {
    let (_dir, path) = write_docx(&format!(r#"<w:p w14:paraId="0000000A">{content}</w:p>"#));
    let ops = format!(r#"[{{"at":"0000000A",{op}}}]"#);
    run_plan(&path, &path, mode, &ops).unwrap_or_else(|e| panic!("{mode} {ops}: {e}"));
    let xml = main_xml(&path);
    let (_, p) = xml.split_once(r#"w14:paraId="0000000A""#).unwrap();
    let mut out = String::new();
    let mut deleted = false;
    for piece in p.split_once("</w:p>").unwrap().0.split('<').skip(1) {
        let (tag, text) = piece.split_once('>').unwrap();
        let id = || tag.split_once(r#"w:id=""#).unwrap().1.split('"').next();
        match tag.split([' ', '/']).find(|s| !s.is_empty()).unwrap() {
            "w:commentRangeStart" | "w:bookmarkStart" => out += &format!("<{}", id().unwrap()),
            "w:commentRangeEnd" | "w:bookmarkEnd" => out += &format!("{}>", id().unwrap()),
            "w:commentReference" => out.push('*'),
            "w:delText" => deleted = !tag.starts_with('/'),
            _ => {}
        }
        if !deleted {
            out += text;
        }
    }
    out
}

/// parts is a paragraph's content written as shown shows it: ranges 1 to 4
/// are bookmarks, 5 to 9 comments; `[` and `]` hold a hyperlink, `(` and
/// `)` the insertion of another author, `{` and `}` one of the plan's.
fn parts(s: &str) -> String {
    let mut out = String::new();
    let mut text = String::new();
    let mut chars = s.chars().peekable();
    let run = |text: &mut String, out: &mut String| {
        if !text.is_empty() {
            *out += &format!(r#"<w:r><w:t xml:space="preserve">{text}</w:t></w:r>"#);
            text.clear();
        }
    };
    let name = |id: char| if id < '5' { "bookmark" } else { "commentRange" };
    let made = |id: i64, by: &str| {
        format!(r#"<w:ins w:id="{id}" w:author="{by}" w:date="2020-01-01T00:00:00Z">"#)
    };
    while let Some(c) = chars.next() {
        if !matches!(c, '<' | '*' | '[' | ']' | '(' | ')' | '{' | '}') && chars.peek() != Some(&'>')
        {
            text.push(c);
            continue;
        }
        run(&mut text, &mut out);
        out += &match c {
            '<' => {
                let id = chars.next().unwrap();
                let named = if id < '5' {
                    format!(r#" w:name="b{id}""#)
                } else {
                    String::new()
                };
                format!(r#"<w:{}Start w:id="{id}"{named}/>"#, name(id))
            }
            '*' => r#"<w:r><w:commentReference w:id="5"/></w:r>"#.into(),
            '[' => r#"<w:hyperlink w:anchor="b1">"#.into(),
            ']' => "</w:hyperlink>".into(),
            '(' => made(90, "Bob"),
            '{' => made(91, "Law Author"),
            ')' | '}' => "</w:ins>".into(),
            id => {
                chars.next();
                format!(r#"<w:{}End w:id="{id}"/>"#, name(id))
            }
        };
    }
    run(&mut text, &mut out);
    out
}

#[test]
fn text_beside_ranges() {
    let insert = |select: &str, position: &str| {
        let select = if select.is_empty() {
            String::new()
        } else {
            format!(r#""select":"{select}","#)
        };
        format!(r#""op":"text.insert",{select}"position":"{position}","with":"X""#)
    };
    let replace = |select: &str, with: &str| {
        format!(r#""op":"text.replace","select":"{select}","with":"{with}""#)
    };
    for (content, op, want) in [
        // After a selection: after the ranges that end there.
        ("by <5AB5>*.", insert("AB", "after"), "by <5AB5>*X."),
        ("by <1AB1>.", insert("AB", "after"), "by <1AB1>X."),
        ("by <1<5AB5>*1>.", insert("AB", "after"), "by <1<5AB5>*1>X."),
        ("by <1AB1><2C2>", insert("AB", "after"), "by <1AB1>X<2C2>"),
        ("by <1AB<2C2>1>", insert("AB", "after"), "by <1ABX<2C2>1>"),
        ("by <1[AB]1>.", insert("AB", "after"), "by <1AB1>X."),
        ("by <1(AB)1>.", insert("AB", "after"), "by <1AB1>X."),
        ("by <1{AB}1>.", insert("AB", "after"), "by <1AB1>X."),
        ("by <1ABC1>.", insert("AB", "after"), "by <1ABXC1>."),
        // Before one: before the ranges that start there, after those that
        // end there.
        ("by <5AB5>*.", insert(".", "before"), "by <5AB5>*X."),
        ("by <5AB5>*.", insert("AB", "before"), "by X<5AB5>*."),
        ("<1A1><2B2>", insert("B", "before"), "<1A1>X<2B2>"),
        ("<2A<1C2>B1>", insert("B", "before"), "<2A<1C2>XB1>"),
        ("a<3b<1{AB}1>3>", insert("AB", "before"), "a<3bX<1AB1>3>"),
        // The paragraph's start and end.
        ("<1AB1>", insert("", "before"), "X<1AB1>"),
        ("<1{AB}1>", insert("", "before"), "X<1AB1>"),
        ("<1AB1><2", insert("", "after"), "<1AB1><2X"),
        ("<5AB5>*", insert("", "after"), "<5AB5>*X"),
        ("<1<2", insert("", "before"), "X<1<2"),
        // A replacement stays in the ranges of what it replaces, and
        // outside those beside it.
        ("by <5AB5>*.", replace(".", " (C)."), "by <5AB5>* (C)."),
        ("by <1AB1>.", replace("AB", "ABC"), "by <1ABC1>."),
        ("by <1AB1>.", replace("AB", "CAB"), "by <1CAB1>."),
        ("by <1AB1>.", replace("AB", "CD"), "by <1CD1>."),
        ("<1AB1>.", replace("AB", "CD"), "<1CD1>."),
    ] {
        for mode in [DIRECT, TRACK] {
            assert_eq!(
                shown(&parts(content), mode, &op),
                want,
                "{mode} {content} {op}"
            );
        }
    }
}
