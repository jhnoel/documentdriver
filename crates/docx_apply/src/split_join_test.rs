//! paragraph.split and paragraph.join: the paragraph break alone changes,
//! rejecting gives the input back with its ids, direct mode is the tracked
//! change accepted, and each undoes the other.
use crate::laws_test::{
    LAW_AUTHOR, body_paragraph_ids, joined_suite, law_inputs, main_xml, read_file, refusal,
    run_plan, settle_file, view_opt, write_docx,
};
use laws::{DIRECT, ModeClass, ModeSuite, TRACK};

/// A paragraph with id, property XML and content XML.
fn para(id: &str, props: &str, content: &str) -> String {
    let props = if props.is_empty() {
        String::new()
    } else {
        format!("<w:pPr>{props}</w:pPr>")
    };
    format!(r#"<w:p w14:paraId="{id}">{props}{content}</w:p>"#)
}

/// A run holding text, with run property XML.
fn run(props: &str, text: &str) -> String {
    format!(r#"<w:r><w:rPr>{props}</w:rPr><w:t xml:space="preserve">{text}</w:t></w:r>"#)
}

/// read's markup of the file at path, addresses included.
fn markup(path: &str) -> String {
    let opt = docx_read::Options {
        equation: view_opt().equation,
        ..Default::default()
    };
    let read = docx_read::read(&read_file(path), "document", "", &opt)
        .unwrap()
        .object();
    let markup = read.get("markup").and_then(|m| m.as_str());
    markup.expect("read gives markup").to_string()
}

/// markup with the two pieces of a link, or of one author's insertion, that
/// meet as one: undoing a split inside one joins the paragraphs, not these.
fn whole(path: &str) -> String {
    let m = markup(path).replace(r##"</u></a><a href="#x"><u>"##, "");
    let second = r#"</ins><ins data-revision=""#;
    let Some((before, after)) = m.split_once(second) else {
        return m;
    };
    let (_, text) = after.split_once('>').expect("a closed tag");
    format!("{before}{text}")
}

/// The text of each body paragraph of the file at path, in order, as a
/// reader of the final view sees it once every change is accepted.
fn texts(path: &str) -> Vec<String> {
    let d = docx_model::open_document(&read_file(path)).unwrap();
    let ps = d.xml.paragraphs();
    let text = |p: &docx_model::Paragraph| docx_span::read(p.node).text(docx_model::View::Current);
    ps.iter().map(text).collect()
}

/// The plan that splits id at select.
fn split(id: &str, select: &str, position: &str) -> String {
    format!(
        r#"{{"op":"paragraph.split","at":"{id}","select":"{select}","position":"{position}","as":"second"}}"#
    )
}

/// The plan that joins id with the paragraph after it.
fn join(id: &str) -> String {
    format!(r#"{{"op":"paragraph.join","at":"{id}"}}"#)
}

/// Applies ops in mode to a document holding body and returns the file.
fn apply(body: &str, mode: &str, ops: &str) -> (laws::TempDir, String) {
    let doc = write_docx(body);
    run_plan(&doc.1, &doc.1, mode, &format!("[{ops}]"))
        .unwrap_or_else(|e| panic!("{mode} [{ops}]: {e}"));
    doc
}

/// The deleted and inserted text of an XML part.
fn rewrites(xml: &str) -> bool {
    xml.contains("<w:delText")
}

const REV: &str = r#"w:id="77" w:author="Other" w:date="2020-01-01T00:00:00Z""#;

/// The documents a split is tried on: name, body, the text to split at,
/// and the paragraphs it leaves. The split paragraph is 0000000A.
fn cases() -> Vec<(&'static str, String, &'static str, Vec<&'static str>)> {
    let end = para("0000000E", "", &run("", "end"));
    let one = |content: &str| para("0000000A", r#"<w:jc w:val="center"/>"#, content) + &end;
    vec![
        (
            "inside a run",
            one(&run("<w:b/>", "One. Two.")),
            " Two",
            vec!["One.", " Two.", "end"],
        ),
        (
            "between runs",
            one(&(run("<w:b/>", "One.") + &run("<w:i/>", "Two."))),
            "Two",
            vec!["One.", "Two.", "end"],
        ),
        (
            "inside a link",
            one(&format!(
                r#"{}<w:hyperlink w:anchor="x">{}</w:hyperlink>{}"#,
                run("", "a "),
                run("<w:u w:val=\"single\"/>", "one two"),
                run("", " z")
            )),
            "two",
            vec!["a one ", "two z", "end"],
        ),
        (
            "at a link's start",
            one(&format!(
                r#"{}<w:hyperlink w:anchor="x">{}</w:hyperlink>"#,
                run("", "a "),
                run("", "link")
            )),
            "link",
            vec!["a ", "link", "end"],
        ),
        (
            "inside a bookmark",
            one(&format!(
                r#"<w:bookmarkStart w:id="1" w:name="b"/>{}<w:bookmarkEnd w:id="1"/>"#,
                run("", "one two")
            )),
            "two",
            vec!["one ", "two", "end"],
        ),
        (
            "inside another author's insertion",
            one(&format!(
                "{}<w:ins {REV}>{}</w:ins>",
                run("", "a "),
                run("", "one two")
            )),
            "two",
            vec!["a one ", "two", "end"],
        ),
        (
            "after only inserted text",
            one(&format!(
                "<w:ins {REV}>{}</w:ins>{}",
                run("", "new "),
                run("", "old")
            )),
            "old",
            vec!["new ", "old", "end"],
        ),
        (
            "beside another author's deletion",
            one(&format!(
                r#"{}<w:del {REV}><w:r><w:delText>gone</w:delText></w:r></w:del>{}"#,
                run("", "one "),
                run("", "two")
            )),
            "two",
            vec!["one ", "two", "end"],
        ),
        (
            "with pending properties",
            para(
                "0000000A",
                &format!(
                    r#"<w:jc w:val="right"/><w:pPrChange {REV}><w:pPr><w:jc w:val="left"/></w:pPr></w:pPrChange>"#
                ),
                &run("", "one two"),
            ) + &end,
            "two",
            vec!["one ", "two", "end"],
        ),
        (
            "with a pending numbering",
            para(
                "0000000A",
                &format!(
                    r#"<w:numPr><w:ilvl w:val="0"/><w:numId w:val="0"/><w:ins {REV}/></w:numPr>"#
                ),
                &run("", "one two"),
            ) + &end,
            "two",
            vec!["one ", "two", "end"],
        ),
        (
            "in a paragraph another author inserted",
            para(
                "0000000A",
                &format!("<w:rPr><w:ins {REV}/><w:b/></w:rPr>"),
                &format!(
                    r#"<w:ins {}>{}</w:ins>"#,
                    REV.replace("77", "78"),
                    run("", "one two")
                ),
            ) + &end,
            "two",
            vec!["one ", "two", "end"],
        ),
        (
            "at the end of only inserted text",
            one(&format!("<w:ins {REV}>{}</w:ins>", run("", "one"))),
            "",
            vec!["one", "", "end"],
        ),
        (
            "ending a section",
            para(
                "0000000A",
                r#"<w:rPr><w:b/></w:rPr><w:sectPr><w:pgSz w:w="9000" w:h="9000"/></w:sectPr>"#,
                &run("", "one two"),
            ) + &end,
            "two",
            vec!["one ", "two", "end"],
        ),
        (
            "around an object",
            one(&format!(
                r#"{}<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>x</m:t></m:r></m:oMath>{}"#,
                run("", "one "),
                run("", "two")
            )),
            "two",
            vec!["one \u{fffc}", "two", "end"],
        ),
    ]
}

/// Each case: the break alone is revised, the texts are as they should be,
/// rejecting gives read's markup of the input back with the ids, accepting
/// gives the direct result, and a join in the same or a later plan undoes
/// the split.
#[test]
fn split_a_paragraph() {
    for (name, body, select, want) in cases() {
        let input = write_docx(&body);
        let op = if select.is_empty() {
            r#"{"op":"paragraph.split","at":"0000000A","position":"after"}"#.to_string()
        } else {
            split("0000000A", select, "before")
        };
        let track = apply(&body, TRACK, &op);
        let direct = apply(&body, DIRECT, &op);
        let xml = main_xml(&track.1);
        assert_eq!(texts(&track.1), want, "{name}: {xml}");
        assert_eq!(texts(&direct.1), want, "{name}");
        assert_eq!(rewrites(&xml), rewrites(&body), "{name}: {xml}");
        let authored = xml.matches(LAW_AUTHOR).count();
        assert_eq!(authored, 1, "{name}: one revision, the break: {xml}");
        assert!(!main_xml(&direct.1).contains(LAW_AUTHOR), "{name}");

        // What another author has pending stays pending in both halves, so
        // only the split is settled to compare.
        let ours = |src: &str, dst: &str, action: &str| {
            let ops =
                format!(r#"[{{"op":"revision.{action}","all":true,"author":"{LAW_AUTHOR}"}}]"#);
            run_plan(src, dst, DIRECT, &ops).unwrap();
        };
        let settled = track.0.file("settled.docx");
        ours(&track.1, &settled, "accept");
        assert_eq!(whole(&settled), whole(&direct.1), "{name}: accepted");
        ours(&track.1, &settled, "reject");
        assert_eq!(whole(&settled), whole(&input.1), "{name}: rejected {xml}");

        // Everything settled, both authors'.
        for accept in [true, false] {
            settle_file(&track.1, &settled, accept).unwrap();
            let want = track.0.file("want.docx");
            let from = if accept { &direct.1 } else { &input.1 };
            settle_file(from, &want, accept).unwrap();
            assert_eq!(
                whole(&settled),
                whole(&want),
                "{name}: all, accept {accept}"
            );
        }

        // The first paragraph, by the id read shows it under.
        let first = body_paragraph_ids(&track.1).remove(0);
        let undone = track.0.file("undone.docx");
        run_plan(&track.1, &undone, TRACK, &format!("[{}]", join(&first))).unwrap();
        assert!(!main_xml(&undone).contains(LAW_AUTHOR), "{name}: undone");
        assert_eq!(whole(&undone), whole(&input.1), "{name}: undone");
    }
}

/// Which half has the id, and that `as` is the second either way.
#[test]
fn split_ids_and_alias() {
    let body = para("0000000A", "", &run("", "one two")) + &para("0000000E", "", "");
    let center = r#"{"op":"paragraph.format","at":"$second","alignment":"center"}"#;
    let cases = [
        // op, texts, index of 0000000A
        (
            split("0000000A", "two", "before"),
            vec!["one ", "two", ""],
            0,
        ),
        (
            split("0000000A", "one", "after"),
            vec!["one", " two", ""],
            0,
        ),
        (
            split("0000000A", "two", "after"),
            vec!["one two", "", ""],
            0,
        ),
        (
            split("0000000A", "one", "before"),
            vec!["", "one two", ""],
            1,
        ),
        (
            r#"{"op":"paragraph.split","at":"0000000A","position":"after","as":"second"}"#.into(),
            vec!["one two", "", ""],
            0,
        ),
        (
            r#"{"op":"paragraph.split","at":"0000000A","position":"before","as":"second"}"#.into(),
            vec!["", "one two", ""],
            1,
        ),
        (
            r#"{"op":"paragraph.split","at":"0000000E","position":"after","as":"second"}"#.into(),
            vec!["one two", "", ""],
            0,
        ),
    ];
    for (op, want, kept) in cases {
        for mode in [TRACK, DIRECT] {
            let doc = apply(&body, mode, &format!("{op},{center}"));
            assert_eq!(texts(&doc.1), want, "{mode} {op}");
            let ids = body_paragraph_ids(&doc.1);
            assert_eq!(ids[kept], "0000000A", "{mode} {op}: {ids:?}");
            let xml = main_xml(&doc.1);
            let second = if op.contains("0000000E") { 2 } else { 1 };
            let centered: Vec<bool> = xml
                .split("</w:p>")
                .take(3)
                .map(|p| p.contains(r#"<w:jc w:val="center"/>"#))
                .collect();
            let want: Vec<bool> = (0..3).map(|i| i == second).collect();
            assert_eq!(centered, want, "{mode} {op}: {xml}");
            if mode == TRACK {
                let settled = doc.0.file("settled.docx");
                settle_file(&doc.1, &settled, false).unwrap();
                assert_eq!(
                    markup(&settled),
                    markup(&write_docx(&body).1),
                    "{op}: rejected"
                );
            }
        }
    }
}

/// A join keeps both texts live, takes the second's properties and id, and a
/// split at the same point takes it back.
#[test]
fn join_paragraphs() {
    let a = para(
        "0000000A",
        r#"<w:jc w:val="right"/>"#,
        &run("<w:b/>", "one"),
    );
    let empty = para("0000000A", "", "");
    let b = para(
        "0000000B",
        r#"<w:jc w:val="center"/>"#,
        &run("<w:i/>", "two"),
    );
    let end = para("0000000E", "", "");
    for (name, body, id) in [
        ("two texts", [&*a, &b, &end].concat(), "0000000B"),
        ("an empty first", [&*empty, &b, &end].concat(), "0000000B"),
        ("an empty second", [&*a, &end].concat(), "0000000A"),
        (
            "past a bookmark",
            [
                &*a,
                r#"<w:bookmarkStart w:id="1" w:name="b"/><w:bookmarkEnd w:id="1"/>"#,
                &b,
                &end,
            ]
            .concat(),
            "0000000B",
        ),
    ] {
        let input = write_docx(&body);
        let track = apply(&body, TRACK, &join("0000000A"));
        let direct = apply(&body, DIRECT, &join("0000000A"));
        let xml = main_xml(&track.1);
        assert!(!rewrites(&xml), "{name}: {xml}");
        assert_eq!(xml.matches(LAW_AUTHOR).count(), 1, "{name}: {xml}");
        assert_eq!(body_paragraph_ids(&direct.1)[0], id, "{name}");
        let settled = track.0.file("settled.docx");
        settle_file(&track.1, &settled, true).unwrap();
        assert_eq!(markup(&settled), markup(&direct.1), "{name}: accepted");
        settle_file(&track.1, &settled, false).unwrap();
        assert_eq!(markup(&settled), markup(&input.1), "{name}: rejected");
        // Again: nothing more to do.
        run_plan(
            &track.1,
            &settled,
            TRACK,
            &format!("[{}]", join("0000000A")),
        )
        .unwrap();
        assert_eq!(main_xml(&settled), xml, "{name}: joined again");
    }
    // Undone from either side of the point.
    let body = [&*a, &b, &end].concat();
    let track = apply(&body, TRACK, &join("0000000A"));
    for op in [
        r#"{"op":"paragraph.split","at":"0000000A","position":"after"}"#,
        r#"{"op":"paragraph.split","at":"0000000B","position":"before"}"#,
        r#"{"op":"paragraph.split","at":"0000000A","select":"one","position":"after"}"#,
    ] {
        let undone = track.0.file("undone.docx");
        run_plan(&track.1, &undone, TRACK, &format!("[{op}]")).unwrap();
        assert_eq!(main_xml(&undone), main_xml(&write_docx(&body).1), "{op}");
    }
}

/// What the two operations refuse, and where.
#[test]
fn split_and_join_refusals() {
    let table = r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid><w:tr><w:tc><w:tcPr><w:tcW w:w="100" w:type="dxa"/></w:tcPr><w:p w14:paraId="0000000C"/></w:tc></w:tr></w:tbl>"#;
    let field = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>REF x</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>one two</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let end = para("0000000E", "", "");
    let deleted = para(
        "0000000A",
        &format!("<w:rPr><w:del {REV}/></w:rPr>"),
        &run("", "one two"),
    );
    let moved = para(
        "0000000A",
        &format!("<w:rPr><w:moveTo {REV}/></w:rPr>"),
        &run("", "one two"),
    );
    let section = para("0000000A", "<w:sectPr/>", &run("", "one two"));
    let simple = r#"<w:fldSimple w:instr="REF x"><w:r><w:t>one two</w:t></w:r></w:fldSimple>"#;
    let controlled = format!(
        "<w:sdt><w:sdtContent>{}{end}</w:sdtContent></w:sdt>{}",
        para("0000000A", "", &run("", "one two")),
        para("0000000F", "", "")
    );
    let at_two = split("0000000A", "two", "before");
    let both = &[TRACK, DIRECT][..];
    for (name, body, op, modes, path) in [
        (
            "in a field",
            para("0000000A", "", field) + &end,
            &at_two,
            both,
            "select",
        ),
        (
            "in a simple field",
            para("0000000A", "", simple) + &end,
            &at_two,
            both,
            "select",
        ),
        ("a tracked move", moved + &end, &at_two, both, "at"),
        ("join the last", end.clone(), &join("0000000E"), both, "at"),
        (
            "join before a table",
            para("0000000A", "", "") + table + &end,
            &join("0000000A"),
            both,
            "at",
        ),
        (
            "join in a cell",
            table.to_string() + &end,
            &join("0000000C"),
            both,
            "at",
        ),
        (
            "join over a section break",
            section + &end,
            &join("0000000A"),
            both,
            "at",
        ),
        (
            "split in a content control",
            controlled.clone(),
            &at_two,
            both,
            "at",
        ),
        (
            "join in a content control",
            controlled,
            &join("0000000A"),
            both,
            "at",
        ),
        (
            "join a pending join",
            deleted + &end,
            &join("0000000A"),
            &[DIRECT][..],
            "at",
        ),
    ] {
        for mode in modes {
            let doc = write_docx(&body);
            let err = run_plan(&doc.1, &doc.1, mode, &format!("[{op}]")).unwrap_err();
            let d = refusal(&err).unwrap_or_else(|| panic!("{name}, {mode}: {err}"));
            assert_eq!(d.code, "operation_failed", "{name}, {mode}: {d:?}");
            assert_eq!(d.path, format!("ops[0].{path}"), "{name}, {mode}: {d:?}");
        }
    }
}

/// The change-mode laws on the law documents: every body paragraph split at
/// its end, and joined with the next where it can be.
fn laws_of(input: usize) {
    let input = &law_inputs()[input];
    for id in body_paragraph_ids(input) {
        let ops = [
            format!(r#"{{"op":"paragraph.split","at":"{id}","position":"after"}}"#),
            format!(r#"{{"op":"paragraph.split","at":"{id}","position":"before"}}"#),
            join(&id),
        ];
        for op in ops {
            ModeSuite {
                class: ModeClass::Whole,
                guarded: Some(Box::new(|mode, e| {
                    mode == DIRECT
                        && refusal(e).is_some_and(|d| {
                            d.message
                                .contains("a paragraph break that is a tracked deletion")
                        })
                })),
                ..joined_suite(op.clone(), format!("[{op}]"))
            }
            .check(input);
        }
    }
}

#[test]
fn split_and_join_laws_rich() {
    laws_of(0);
}

#[test]
fn split_and_join_laws_mixed() {
    laws_of(1);
}

#[test]
fn split_and_join_laws_sections() {
    laws_of(2);
}

/// Applies ops to body in track mode with everything accepted, and in direct
/// mode, and gives both markups without the ids a split makes.
fn both_ways(body: &str, ops: &str) -> [String; 2] {
    let track = apply(body, TRACK, ops);
    let settled = track.0.file("settled.docx");
    settle_file(&track.1, &settled, true).unwrap();
    [settled, apply(body, DIRECT, ops).1.clone()].map(|p| texts_and_props(&p))
}

/// Each body paragraph of the file at path: whether centred, and its text.
fn texts_and_props(path: &str) -> String {
    let m = markup(path);
    let kept = m.lines().filter(|l| l.starts_with("<p"));
    let line = |l: &str| {
        let (tag, text) = l.split_once('>').expect("a tag");
        format!("{}|{text}\n", tag.contains("center"))
    };
    kept.map(line).collect()
}

/// A name given to a paragraph earlier in the plan names its first half after
/// a split, in both modes, and names the whole after a join.
#[test]
fn names_after_a_split() {
    let body = para("0000000A", "", &run("", "a")) + &para("0000000E", "", &run("", "end"));
    let insert = r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":"Heading body","as":"n"}"#;
    let centre =
        |at: &str| format!(r#"{{"op":"paragraph.format","at":"{at}","alignment":"center"}}"#);
    let parted = split("$n", "body", "before");
    for (ops, want) in [
        (
            format!(r#"{insert},{parted},{{"op":"paragraph.delete","at":"$n"}}"#),
            "false|a</p>\nfalse|body</p>\nfalse|end</p>\n",
        ),
        (
            format!("{insert},{parted},{}", centre("$n")),
            "false|a</p>\ntrue|Heading </p>\nfalse|body</p>\nfalse|end</p>\n",
        ),
    ] {
        let [track, direct] = both_ways(&body, &ops);
        assert_eq!(track, want, "track {ops}");
        assert_eq!(direct, want, "direct {ops}");
    }
    // Joined again: tracked, the split is undone and the name holds; direct,
    // the second's id stays, and the refusal of the first's names it.
    let ops = format!("{insert},{parted},{},{}", join("$n"), centre("$n"));
    let track = apply(&body, TRACK, &ops);
    let whole = r#"text-align:center;"><ins data-revision"#;
    assert_eq!(markup(&track.1).matches(whole).count(), 1);
    let doc = write_docx(&body);
    let err = run_plan(&doc.1, &doc.1, DIRECT, &format!("[{ops}]")).unwrap_err();
    let d = refusal(&err).expect("a refusal");
    assert!(d.message.contains("was joined into"), "{d:?}");
    // The original id after a split that is joined again.
    let parted = split("0000000A", "two", "before");
    let body = para("0000000A", "", &run("", "one two")) + &para("0000000E", "", "");
    let ops = format!("{parted},{},{}", join("0000000A"), centre("0000000A"));
    let track = apply(&body, TRACK, &ops);
    assert_eq!(body_paragraph_ids(&track.1), ["0000000A", "0000000E"]);
}

/// The same where the first half is the author's insertion and so gives the
/// paragraph's id to the second: the name goes with the text, not the id.
#[test]
fn names_after_a_split_of_inserted_text() {
    let body = para("0000000A", "", &run("", "one two")) + &para("0000000E", "", &run("", "end"));
    let insert = r#"{"op":"text.insert","at":"0000000A","select":"one","position":"after","html":" new text"}"#;
    let split = |at: &str, select: &str, name: &str| {
        format!(
            r#"{{"op":"paragraph.split","at":"{at}","select":"{select}","position":"after","as":"{name}"}}"#
        )
    };
    let twice = format!(
        "{insert},{},{}",
        split("0000000A", "new", "mid"),
        split("$mid", " text", "last")
    );
    let centre =
        |at: &str| format!(r#"{{"op":"paragraph.format","at":"{at}","alignment":"center"}}"#);
    for (op, want) in [
        (
            r#"{"op":"paragraph.delete","at":["$mid"]}"#.to_string(),
            "false|one new</p>\nfalse| two</p>\nfalse|end</p>\n",
        ),
        (
            centre("$mid"),
            "false|one new</p>\ntrue| text</p>\nfalse| two</p>\nfalse|end</p>\n",
        ),
        (
            centre("$last"),
            "false|one new</p>\nfalse| text</p>\ntrue| two</p>\nfalse|end</p>\n",
        ),
    ] {
        let [track, direct] = both_ways(&body, &format!("{twice},{op}"));
        assert_eq!(track, want, "track {op}");
        assert_eq!(direct, want, "direct {op}");
    }
    // Rejecting still gives the paragraph and its id back.
    let doc = apply(&body, TRACK, &twice);
    let settled = doc.0.file("settled.docx");
    settle_file(&doc.1, &settled, false).unwrap();
    assert_eq!(markup(&settled), markup(&write_docx(&body).1));
}

/// Deleting a paragraph leaves the others their ids and properties, whether
/// or not a comment stands in it: its marker is no text.
#[test]
fn delete_a_commented_paragraph() {
    let two = para("0000000A", "", &run("", "one"))
        + &para("0000000B", r#"<w:jc w:val="center"/>"#, &run("", "two"));
    let comment = |at: &str, select: &str| {
        format!(r#"{{"op":"comment.add","at":"{at}","select":"{select}","text":"note"}}"#)
    };
    let delete = |id: &str| format!(r#"{{"op":"paragraph.delete","at":["{id}"]}}"#);
    // The last paragraph, and one before another.
    for (gone, kept, select) in [
        ("0000000B", "0000000A", "two"),
        ("0000000A", "0000000B", "one"),
    ] {
        for ops in [
            delete(gone),
            format!("{},{}", comment(gone, select), delete(gone)),
        ] {
            let track = apply(&two, TRACK, &ops);
            let settled = track.0.file("settled.docx");
            settle_file(&track.1, &settled, true).unwrap();
            for path in [settled, apply(&two, DIRECT, &ops).1.clone()] {
                assert_eq!(body_paragraph_ids(&path), [kept], "{ops}");
                assert_eq!(
                    markup(&path).contains("center"),
                    kept == "0000000B",
                    "{ops}"
                );
            }
        }
    }
    // The middle paragraph is all the author's insertion.
    let body = para("0000000A", "", &run("", "one two")) + &para("0000000E", "", &run("", "end"));
    let split = |at: &str, select: &str, name: &str| {
        format!(
            r#"{{"op":"paragraph.split","at":"{at}","select":"{select}","position":"after","as":"{name}"}}"#
        )
    };
    let made = format!(
        r#"{{"op":"text.insert","at":"0000000A","select":"one","position":"after","html":" as I see it"}},{},{},{}"#,
        comment("0000000A", "I see"),
        split("0000000A", "I see", "mid"),
        split("$mid", " it", "last"),
    );
    let doc = apply(&body, TRACK, &made);
    let ids = body_paragraph_ids(&doc.1);
    assert_eq!(texts(&doc.1), ["one as I see", " it", " two", "end"]);
    run_plan(&doc.1, &doc.1, TRACK, &format!("[{}]", delete(&ids[1]))).unwrap();
    assert_eq!(texts(&doc.1), ["one as I see", " two", "end"]);
    assert_eq!(body_paragraph_ids(&doc.1), [&*ids[0], &*ids[2], &*ids[3]]);
    // The comment is on text of the first paragraph, and stays.
    let settled = doc.0.file("settled.docx");
    settle_file(&doc.1, &settled, true).unwrap();
    for path in [&doc.1, &settled] {
        let xml = main_xml(path);
        assert_eq!(xml.matches("<w:commentReference ").count(), 1, "{xml}");
        assert!(!xml.contains("<w:del "), "{xml}");
    }
}

/// A range that ends, or starts, between two paragraphs still covers the
/// same text once they are joined.
#[test]
fn join_keeps_ranges() {
    let part = |id: &str, content: &str| para(id, "", content);
    let (start, stop) = (
        r#"<w:bookmarkStart w:id="3" w:name="q"/>"#,
        r#"<w:bookmarkEnd w:id="3"/>"#,
    );
    for (name, body, before, inside) in [
        (
            "ends between",
            part("0000000A", &(run("", "x ") + start + &run("", "a")))
                + stop
                + &part("0000000B", &run("", "b")),
            "x ",
            "a",
        ),
        (
            "starts between",
            part("0000000A", &run("", "a"))
                + start
                + &part("0000000B", &(run("", "b") + stop + &run("", "c"))),
            "a",
            "b",
        ),
    ] {
        let body = body + &para("0000000E", "", "");
        let track = apply(&body, TRACK, &join("0000000A"));
        let settled = track.0.file("settled.docx");
        settle_file(&track.1, &settled, true).unwrap();
        let direct = apply(&body, DIRECT, &join("0000000A"));
        for path in [&settled, &direct.1] {
            let xml = main_xml(path);
            let (left, rest) = xml.split_once("<w:bookmarkStart").expect("a start");
            let (held, _) = rest.split_once("<w:bookmarkEnd").expect("an end after it");
            let text = |s: &str| -> String {
                let runs = s.split("<w:t xml:space=\"preserve\">").skip(1);
                runs.map(|t| t.split('<').next().unwrap()).collect()
            };
            assert_eq!(
                (&*text(left), &*text(held)),
                (before, inside),
                "{name}: {xml}"
            );
        }
        settle_file(&track.1, &settled, false).unwrap();
        assert_eq!(main_xml(&settled), main_xml(&write_docx(&body).1), "{name}");
    }
}

/// The point just before or after a field, or at the start of a content
/// control, is outside it.
#[test]
fn split_beside_an_object() {
    let field = r#"<w:r><w:fldChar w:fldCharType="begin"/></w:r><w:r><w:instrText>REF x</w:instrText></w:r><w:r><w:fldChar w:fldCharType="separate"/></w:r><w:r><w:t>FLD</w:t></w:r><w:r><w:fldChar w:fldCharType="end"/></w:r>"#;
    let control =
        r#"<w:sdt><w:sdtPr/><w:sdtContent><w:r><w:t>FLD</w:t></w:r></w:sdtContent></w:sdt>"#;
    for object in [field, control, &(field.to_string() + field)] {
        let body = para("0000000A", "", &(run("", "a ") + object + &run("", " z")))
            + &para("0000000E", "", "");
        let twice = object.matches("begin").count() == 2;
        for (position, want) in [("before", ["a ", "FLD z"]), ("after", ["a FLD", " z"])] {
            let want = match (twice, position) {
                (true, "before") => ["a ", "FLDFLD z"],
                (true, _) => ["a FLD", "FLD z"],
                _ => want,
            };
            let op = format!(
                r#"{{"op":"paragraph.split","at":"0000000A","select":"FLD","occurrence":1,"position":"{position}"}}"#
            );
            for mode in [TRACK, DIRECT] {
                let doc = apply(&body, mode, &op);
                assert_eq!(texts(&doc.1)[..2], want, "{mode} {position} {object}");
                for half in main_xml(&doc.1).split("</w:p>") {
                    let n = |s: &str| half.matches(s).count();
                    assert_eq!(n(r#""begin""#), n(r#""end""#), "{mode} {position}: {half}");
                }
            }
        }
    }
}

/// Both halves have a pending change of the paragraph mark's formatting.
#[test]
fn split_a_pending_mark_format() {
    let props = format!("<w:rPr><w:b/><w:rPrChange {REV}><w:rPr/></w:rPrChange></w:rPr>");
    let body = para("0000000A", &props, &run("", "one two")) + &para("0000000E", "", "");
    let doc = apply(&body, DIRECT, &split("0000000A", "two", "before"));
    let settled = doc.0.file("settled.docx");
    settle_file(&doc.1, &settled, false).unwrap();
    let xml = main_xml(&settled);
    assert!(!xml.contains("<w:b/>"), "{xml}");
}
