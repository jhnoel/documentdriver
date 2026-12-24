//! comment.add's laws: the change-mode law, and what a comment covers.
use crate::laws_test::*;
use laws::{TempDir, private};

/// commented_text is the text between the markers of the newest comment in
/// the document read's markup (tags removed).
fn commented_text(path: &str) -> String {
    const START: &str = r#"data-comment-start=\""#;
    let opt = docx_read::Options {
        equation: view_opt().equation,
        ..Default::default()
    };
    let o = docx_read::read(&read_file(path), "document", "", &opt)
        .unwrap()
        .object();
    let markup = docx_read::encode(&gostd::json::Value::Object(o), false).unwrap();
    let ids = markup
        .split(START)
        .skip(1)
        .filter_map(|s| s.split('\\').next()?.parse::<u64>().ok());
    let id = ids
        .max()
        .unwrap_or_else(|| panic!("{path}: no comment range in the markup"));
    let range = markup
        .split_once(&format!(r#"{START}{id}\""#))
        .and_then(|(_, s)| s.split_once("></span>"));
    let (covered, _) = range
        .and_then(|(_, s)| s.split_once(&format!(r#"<span data-comment-end=\"{id}\""#)))
        .unwrap_or_else(|| panic!("{path}: comment {id} has no range in the markup"));
    let mut text = String::new();
    for (i, piece) in covered.split('<').enumerate() {
        text += if i == 0 {
            piece
        } else {
            piece.split_once('>').expect("a whole tag").1
        };
    }
    text
}

/// comment.add's change-mode law (track equals direct) for a
/// whole-paragraph comment on the first and last body paragraphs and a
/// comment on a word, whose comment covers exactly the word.
#[test]
fn comment_add_laws() {
    let mut covered = 0;
    for input in law_inputs() {
        let ids = body_paragraph_ids(&input);
        let (Some(first), Some(last)) = (ids.first(), ids.last()) else {
            continue;
        };
        let add =
            |name: &str, ops: &str| same_modes(format!("comment.add {name}"), ops).check(&input);
        add(
            "first",
            &format!(r#"[{{"op":"comment.add","at":"{first}","text":"On the first."}}]"#),
        );
        add(
            "last",
            &format!(r#"[{{"op":"comment.add","at":"{last}","text":" On the last "}}]"#),
        );
        let Some((id, word)) = unique_word(&input) else {
            continue;
        };
        let ops = format!(
            r#"[{{"op":"comment.add","at":"{id}","select":"{word}","text":"On a word & more <x>."}}]"#
        );
        add("word", &ops);
        let doc = private(&input);
        match run_plan(&doc.path, &doc.path, laws::DIRECT, &ops) {
            // A package that cannot take comment parts (rich.docx has no
            // content types stream).
            Err(e) if refusal(&e).is_some() => continue,
            r => r.unwrap_or_else(|e| panic!("{input}: {e}")),
        }
        assert_eq!(
            commented_text(&doc.path),
            word,
            "{input}: what the comment covers"
        );
        covered += 1;
    }
    assert!(covered > 0, "no input took a comment on a word");
}

/// A comment on part of a tracked insertion covers exactly the selection:
/// its markers go inside the w:ins.
#[test]
fn comment_inside_revision() {
    let [_, mixed, _] = law_inputs();
    for mode in [laws::TRACK, laws::DIRECT] {
        let dir = TempDir::new();
        let out = dir.file("out.docx");
        run_plan(
            &mixed,
            &out,
            mode,
            r#"[{"op":"comment.add","at":"10000004","select":"insertion","text":"On my text"}]"#,
        )
        .unwrap();
        assert_eq!(
            commented_text(&out),
            "insertion",
            "{mode}: what the comment covers"
        );
    }
}

/// An edit across a comment's edge is refused with what gets past it: the
/// comment deleted, or a selection inside or outside it.
#[test]
fn comment_edge_refusal() {
    let (dir, src) = write_docx(
        r#"<w:p w14:paraId="0A000001"><w:r><w:t xml:space="preserve">One </w:t></w:r><w:commentRangeStart w:id="3"/><w:r><w:t>two three</w:t></w:r><w:commentRangeEnd w:id="3"/><w:r><w:t xml:space="preserve"> four</w:t></w:r></w:p>"#,
    );
    let out = dir.file("out.docx");
    let replace = |select: &str| {
        format!(r#"[{{"op":"text.replace","at":"0A000001","select":"{select}","with":"x"}}]"#)
    };
    let comment = r#"[{"op":"comment.add","at":"0A000001","select":"One two","text":"t"}]"#;
    for (mode, ops, want) in [
        (
            laws::TRACK,
            replace("One two"),
            "the selection crosses the edge of a comment — before editing this content, delete the comment (comment.delete), or select text wholly inside or wholly outside it",
        ),
        (laws::TRACK, replace("two"), ""),
        (laws::TRACK, replace("four"), ""),
        (
            laws::DIRECT,
            replace("One two"),
            "the selection crosses the edge of a comment",
        ),
        (laws::DIRECT, replace("two"), ""),
        (laws::DIRECT, replace("four"), ""),
        (
            laws::TRACK,
            comment.into(),
            "before commenting on this content, delete the comment (comment.delete)",
        ),
    ] {
        let got = run_plan(&src, &out, mode, &ops)
            .err()
            .map_or(String::new(), |e| e.to_string());
        assert!(
            if want.is_empty() {
                got.is_empty()
            } else {
                got.contains(want)
            },
            "{mode} {ops}: {got}"
        );
    }
}

/// A direct replacement inside a comment's range stays inside it, and one
/// that holds the whole range leaves the comment on the new text. A comment
/// of another part of the paragraph keeps its own.
#[test]
fn comments_stay_on_new_text() {
    let mark = |n: u8| format!(r#"<w:r><w:commentReference w:id="{n}"/></w:r>"#);
    let (dir, src) = write_docx(&format!(
        concat!(
            r#"<w:p w14:paraId="0A000001"><w:commentRangeStart w:id="4"/><w:r><w:t>Zero</w:t></w:r><w:commentRangeEnd w:id="4"/>{}"#,
            r#"<w:r><w:t xml:space="preserve"> one </w:t></w:r><w:commentRangeStart w:id="3"/><w:r><w:t>two three</w:t></w:r><w:commentRangeEnd w:id="3"/>{}"#,
            r#"<w:r><w:t xml:space="preserve"> four</w:t></w:r></w:p>"#,
        ),
        mark(4),
        mark(3)
    ));
    let out = dir.file("out.docx");
    for (select, with, want) in [
        ("two", "2", "Zero[4] one <2 three>[3] four"),
        ("two three", "2", "Zero[4] one <2>[3] four"),
        ("one two three four", "all new", "Zero[4] <all new>[3]"),
        ("two three four", "2", "Zero[4] one <2>[3]"),
        ("one two three", "1 2 three", "Zero[4] <1 2 three>[3] four"),
        (
            "one two three four",
            "one 2 three four",
            "Zero[4] one <2 three>[3] four",
        ),
        ("two three", "", "Zero[4] one <>[3] four"),
    ] {
        let op = format!(
            r#"[{{"op":"text.replace","at":"0A000001","select":"{select}","with":"{with}"}}]"#
        );
        run_plan(&src, &out, laws::DIRECT, &op).unwrap_or_else(|e| panic!("{op}: {e}"));
        let d = docx_model::open_document(&read_file(&out)).unwrap();
        let mut got = String::new();
        d.xml.body().unwrap().walk(&mut |n| {
            let third = docx_model::attr_or(n, "id") == "3";
            match n.local() {
                "t" => got += &docx_model::text_content(n),
                "commentRangeStart" if third => got.push('<'),
                "commentRangeEnd" if third => got.push('>'),
                "commentReference" => got += &format!("[{}]", docx_model::attr_or(n, "id")),
                _ => {}
            }
            true
        });
        assert_eq!(got, want, "{op}");
    }
}

/// comment.add with to covers the text from select in one paragraph to
/// to_select in a later one, in table cells too; reply and resolve keep the
/// range, and deleting the comment in the same plan gives the input back.
#[test]
fn comment_across_paragraphs() {
    let p = |id: &str, text: &str| {
        format!(r#"<w:p w14:paraId="{id}"><w:r><w:t>{text}</w:t></w:r></w:p>"#)
    };
    let cell = |p: &str| format!("<w:tc>{p}</w:tc>");
    let (dir, src) = write_docx(&format!(
        r#"{}{}{}<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="2000"/><w:gridCol w:w="2000"/></w:tblGrid><w:tr>{}{}</w:tr></w:tbl>{}"#,
        p("0A000001", "one two three two"),
        p("0A000002", "middle"),
        p("0A000003", "four five six five"),
        cell(&p("0A000004", "left")),
        cell(&p("0A000005", "right side")),
        p("0A000006", "end"),
    ));
    let out = dir.file("out.docx");
    let read = |path: &str| commented_text(path).replace("\\n", "");
    for (at, want) in [
        (
            r#""at":"0A000001","select":"three","to":"0A000003","to_select":"four five""#,
            "three twomiddlefour five",
        ),
        (
            r#""at":"0A000001","select":"two","occurrence":2,"to":"0A000003","to_select":"five","to_occurrence":2"#,
            "twomiddlefour five six five",
        ),
        (
            r#""at":"0A000001","to":"0A000002""#,
            "one two three twomiddle",
        ),
        (
            r#""at":"0A000003","select":"six","to":"0A000005","to_select":"right""#,
            "six fiveleftright",
        ),
        (
            r#""at":"0A000004","to":"0A000006","to_select":"en""#,
            "leftright sideen",
        ),
    ] {
        for mode in [laws::TRACK, laws::DIRECT] {
            let add = format!(r#"{{"op":"comment.add",{at},"text":"c"}}"#);
            let rest = r#"{"op":"comment.reply","at":"comment:0","text":"r"},{"op":"comment.set_status","at":"comment:0","status":"resolved"}"#;
            run_plan(&src, &out, mode, &format!("[{add},{rest}]")).unwrap();
            assert_eq!(read(&out), want, "{mode} {at}");
            let undo = format!(r#"[{add},{{"op":"comment.delete","at":"comment:0"}}]"#);
            run_plan(&src, &out, mode, &undo).unwrap();
            assert_eq!(main_xml(&out), main_xml(&src), "{mode} {at} deleted");
        }
    }
}

/// What comment.add's to refuses, each at the field that is wrong.
#[test]
fn comment_across_paragraphs_refusals() {
    let boxed = r#"<w:p w14:paraId="0A000004"><w:r><w:pict><w:txbxContent><w:p w14:paraId="0A000005"><w:r><w:t>in a box</w:t></w:r></w:p></w:txbxContent></w:pict></w:r></w:p>"#;
    let (dir, src) = write_docx(&format!(
        r#"<w:p w14:paraId="0A000001"><w:r><w:t>one two</w:t></w:r></w:p><w:p w14:paraId="0A000002"><w:r><w:t>three three</w:t></w:r></w:p>{boxed}"#
    ));
    let out = dir.file("out.docx");
    for (at, want) in [
        (
            r#""at":"0A000002","to":"0A000001""#,
            "operation_failed ops[0].to",
        ),
        (
            r#""at":"0A000001","to":"0A000001""#,
            "operation_failed ops[0].to",
        ),
        (
            r#""at":"0A000001","to":"0A000005""#,
            "operation_failed ops[0].to",
        ),
        (r#""at":"0A000001","to":"0A00000F""#, "not_found ops[0].to"),
        (
            r#""at":"0A000001","to":"0A000002","to_select":"four""#,
            "not_found ops[0].to_select",
        ),
        (
            r#""at":"0A000001","to":"0A000002","to_select":"three""#,
            "ambiguous ops[0].to_select",
        ),
        (
            r#""at":"0A000001","to":"0A000002","to_select":"three","to_occurrence":3"#,
            "not_found ops[0].to_occurrence",
        ),
        (
            r#""at":"0A000001","to_select":"three""#,
            "invalid_operation ops[0].to_select",
        ),
        (
            r#""at":"0A000001","to":"0A000002","to_select":"""#,
            "invalid_operation ops[0].to_select",
        ),
        (
            r#""at":"0A000001","to":"0A000002","to_occurrence":1"#,
            "invalid_operation ops[0].to_occurrence",
        ),
    ] {
        let op = format!(r#"[{{"op":"comment.add",{at},"text":"c"}}]"#);
        let err = run_plan(&src, &out, laws::DIRECT, &op).expect_err(at);
        let d = refusal(&err).unwrap();
        assert_eq!(format!("{} {}", d.code, d.path), want, "{at}: {err}");
    }
}
