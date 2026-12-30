//! Sequences of tracked operations on content earlier tracked operations
//! changed. The rule is R9's: accepting every change leaves what the same
//! operations leave in direct mode; and rejecting every change gives the
//! input's text and properties back.
pub(crate) use crate::laws_test::main_xml;
use crate::laws_test::{LAW_AUTHOR, read_file, run_plan, settle_file, view_opt, write_docx};
use laws::{DIRECT, TRACK, TempDir};

/// para is a body paragraph with id, property XML and content XML.
fn para(id: &str, props: &str, content: &str) -> String {
    let props = if props.is_empty() {
        String::new()
    } else {
        format!("<w:pPr>{props}</w:pPr>")
    };
    format!(r#"<w:p w14:paraId="{id}">{props}{content}</w:p>"#)
}

/// run is a plain run holding text.
fn run(text: &str) -> String {
    format!("<w:r><w:t>{text}</w:t></w:r>")
}

/// equation is an inline equation holding text.
fn equation(text: &str) -> String {
    format!(
        r#"<m:oMath xmlns:m="http://schemas.openxmlformats.org/officeDocument/2006/math"><m:r><m:t>{text}</m:t></m:r></m:oMath>"#
    )
}

/// row is a table row of one cell whose paragraph id holds text.
fn row(id: &str, text: &str) -> String {
    format!(
        r#"<w:tr><w:tc><w:tcPr><w:tcW w:w="100" w:type="dxa"/></w:tcPr>{}</w:tc></w:tr>"#,
        para(id, "", &run(text))
    )
}

/// table is a table of rows.
fn table(rows: &[String]) -> String {
    format!(
        r#"<w:tbl><w:tblPr/><w:tblGrid><w:gridCol w:w="100"/></w:tblGrid>{}</w:tbl>"#,
        rows.concat()
    )
}

/// apply_steps commits each step (the operations of one plan) in turn on
/// a fresh document holding body, and returns it.
fn apply_steps(body: &str, mode: &str, steps: &[String]) -> (TempDir, String) {
    let doc = write_docx(body);
    for ops in steps {
        run_plan(&doc.1, &doc.1, mode, &format!("[{ops}]"))
            .unwrap_or_else(|e| panic!("{mode} [{ops}]: {e}"));
    }
    doc
}

/// unaddressed is read's markup of the file at path without its addresses,
/// which differ between runs that keep different paragraphs.
fn unaddressed(path: &str) -> String {
    let opt = docx_read::Options {
        equation: view_opt().equation,
        ..Default::default()
    };
    let read = docx_read::read(&read_file(path), "document", "", &opt)
        .unwrap()
        .object();
    let markup = read
        .get("markup")
        .and_then(|m| m.as_str())
        .expect("read gives markup");
    let mut out = String::new();
    let mut rest = markup;
    while let Some(at) = [" id=\"", " data-ref=\""]
        .iter()
        .filter_map(|a| rest.find(a).map(|i| (i, i + a.len())))
        .min()
    {
        out += &rest[..at.0];
        rest = rest[at.1..].split_once('"').expect("a closed attribute").1;
    }
    (out + rest).trim().to_string()
}

/// Each sequence as one plan and as one plan per operation, in both modes.
#[test]
fn track_sequences() {
    const CENTER: &str = r#"<w:jc w:val="center"/>"#;
    const RIGHT: &str = r#"<w:jc w:val="right"/>"#;
    const REPLACE_A: &str = r#"{"op":"paragraph.replace","at":"0000000A","html":"<p>second</p>"}"#;
    let (a, b, c) = (
        para("0000000A", "", &run("a")),
        para("0000000B", "", &run("b")),
        para("0000000C", "", &run("c")),
    );
    let abc = [&*a, &b, &c].concat();
    let abc_props = [
        &*a,
        &para("0000000B", CENTER, &run("b")),
        &para("0000000C", RIGHT, &run("c")),
    ]
    .concat();
    let two_eq = [
        &*a,
        &para("0000000B", "", &(equation("x") + &equation("y"))),
        &c,
    ]
    .concat();
    let rows = table(&[row("0000000A", "a"), row("0000000B", "b")]) + &c;
    let del = |id: &str| format!(r#"{{"op":"paragraph.delete","at":["{id}"]}}"#);
    let (del_b, del_c) = (del("0000000B"), del("0000000C"));
    let eq = |n: i32| format!(r#"{{"op":"equation.delete","at":"0000000B/equation:{n}"}}"#);
    let cases: [(&str, &str, [&str; 2]); 15] = [
        (
            "replace an empty paragraph twice",
            &(para("0000000A", "", "") + &b),
            [
                r#"{"op":"paragraph.replace","at":"0000000A","html":"<p>first</p>"}"#,
                REPLACE_A,
            ],
        ),
        (
            "insert text, then replace the paragraph",
            &abc,
            [
                r#"{"op":"text.insert","at":"0000000A","position":"after","with":"INS"}"#,
                REPLACE_A,
            ],
        ),
        (
            "insert text, then replace keeping part of it",
            &abc,
            [
                r#"{"op":"text.insert","at":"0000000A","position":"after","with":" one two three"}"#,
                r#"{"op":"paragraph.replace","at":"0000000A","html":"<p>a one 2 three</p>"}"#,
            ],
        ),
        (
            "format, then a replacement that reverts the format",
            &abc,
            [
                r#"{"op":"paragraph.format","at":"0000000A","alignment":"center"}"#,
                REPLACE_A,
            ],
        ),
        (
            "indent, then a replacement that reverts it",
            &abc,
            [
                r#"{"op":"paragraph.format","at":"0000000A","indent_left":36}"#,
                REPLACE_A,
            ],
        ),
        (
            "delete a row, then its table",
            &rows,
            [
                r#"{"op":"row.delete","at":"table:1/row:2","count":1}"#,
                r#"{"op":"table.delete","at":"table:1"}"#,
            ],
        ),
        (
            "delete both equations, first first",
            &two_eq,
            [&eq(1), &eq(1)],
        ),
        (
            "delete both equations, last first",
            &two_eq,
            [&eq(2), &eq(1)],
        ),
        (
            "delete the last paragraph, then the one before",
            &abc,
            [&del_c, &del_b],
        ),
        (
            "delete the paragraph before the last, then the last",
            &abc,
            [&del_b, &del_c],
        ),
        (
            "the same with other properties",
            &abc_props,
            [&del_c, &del_b],
        ),
        (
            "the same with other properties, forwards",
            &abc_props,
            [&del_b, &del_c],
        ),
        (
            "delete the last paragraph, then format the one before",
            &abc,
            [
                &del_c,
                r#"{"op":"paragraph.format","at":"0000000B","alignment":"center"}"#,
            ],
        ),
        (
            "delete an empty last paragraph, then replace the one before with a format",
            &[&*a, &b, &para("0000000C", RIGHT, "")].concat(),
            [
                &del_c,
                r#"{"op":"paragraph.replace","at":"0000000B","html":"<p style=\"text-align:center\">new</p>"}"#,
            ],
        ),
        (
            "delete the last paragraph, then insert after the one before",
            &abc,
            [
                &del_c,
                r#"{"op":"paragraph.insert","at":"0000000B","position":"after","html":["<p>x</p>","<p>y</p>"]}"#,
            ],
        ),
    ];
    for (name, body, ops) in cases {
        sequence(name, body, ops);
    }
}

/// list.set of the paragraph a deleted tail took the mark of: the tail
/// adopts the list membership too.
#[test]
fn track_list_set_after_a_tail_deletion() {
    let body = para("0000000A", "", &run("a"))
        + &para("0000000B", "", &run("b"))
        + &para("0000000C", "", &run("c"));
    let list = r#"{"op":"list.set","at":["0000000B"],"level":1,"levels":[{"format":"decimal","label":"%1."}]}"#;
    sequence(
        "delete the last paragraph, then list the one before",
        &body,
        [r#"{"op":"paragraph.delete","at":["0000000C"]}"#, list],
    );
}

/// sequence checks ops, as one plan and as a plan each, on a document
/// holding body.
fn sequence(name: &str, body: &str, ops: [&str; 2]) {
    let input = write_docx(body);
    let each = ops.map(String::from);
    let direct = apply_steps(body, DIRECT, &each);
    for (how, steps) in [("one plan", &[ops.join(",")][..]), ("a plan each", &each)] {
        let track = apply_steps(body, TRACK, steps);
        for accept in [true, false] {
            let settled = track.0.file("settled.docx");
            settle_file(&track.1, &settled, accept).unwrap();
            let want = unaddressed(if accept { &direct.1 } else { &input.1 });
            assert_eq!(
                unaddressed(&settled),
                want,
                "{name}, {how}, accept {accept}: tracked {}",
                main_xml(&track.1)
            );
        }
    }
}

/// The format and the list of one paragraph change more than once.
#[test]
fn track_format_again() {
    const HEADING: &str = r#"{"op":"paragraph.format","at":"0000000B","style":"Heading1"}"#;
    const CENTER: &str =
        r#"{"op":"paragraph.format","at":"0000000B","alignment":"center","indent_left":36}"#;
    const LIST: &str = r#"{"op":"list.set","at":["0000000B"],"format":"bullet"}"#;
    const NUMBERS: &str = r#"{"op":"list.set","at":["0000000B"],"format":"decimal","level":2}"#;
    const NO_LIST: &str = r#"{"op":"list.set","at":["0000000B"],"remove":true}"#;
    const WORDS: &str = r#"{"op":"text.replace","at":"0000000B","select":"b","with":"words"}"#;
    for (props, name) in [("", "plain"), (r#"<w:jc w:val="right"/>"#, "right-aligned")] {
        let body = para("0000000A", "", &run("a"))
            + &para("0000000B", props, &run("b"))
            + &para("0000000C", "", &run("c"));
        for ops in [
            [HEADING, LIST],
            [LIST, HEADING],
            [HEADING, CENTER],
            [LIST, NUMBERS],
            [LIST, NO_LIST],
            [&*format!("{HEADING},{WORDS}"), LIST],
        ] {
            sequence(&format!("{name}: {ops:?}"), &body, ops);
            let doc = apply_steps(&body, TRACK, &ops.map(String::from));
            let xml = main_xml(&doc.1);
            assert_eq!(xml.matches("<w:pPrChange ").count(), 1, "{ops:?}: {xml}");
        }
    }
}

/// A pending format change is taken further only by its own author and in
/// track mode: anything else would settle it, or put one author's change
/// under another's name.
#[test]
fn format_over_a_pending_change() {
    let body = |author: &str| {
        let change = format!(
            r#"<w:jc w:val="center"/><w:pPrChange w:id="1" w:author="{author}"><w:pPr/></w:pPrChange>"#
        );
        para("0000000A", &change, &run("a")) + &para("0000000B", "", &run("b"))
    };
    for op in [
        r#"{"op":"paragraph.format","at":"0000000A","space_after":6}"#,
        r#"{"op":"list.set","at":["0000000A"],"format":"bullet"}"#,
    ] {
        for (author, mode, refused) in [
            (LAW_AUTHOR, TRACK, ""),
            ("Ann", TRACK, "another author's pending format change"),
            (LAW_AUTHOR, DIRECT, "a pending format change"),
            ("Ann", DIRECT, "a pending format change"),
        ] {
            let doc = write_docx(&body(author));
            match run_plan(&doc.1, &doc.1, mode, &format!("[{op}]")) {
                Ok(_) => assert_eq!(refused, "", "{author} {mode} {op}"),
                Err(e) => {
                    let e = e.to_string();
                    assert!(
                        !refused.is_empty() && e.contains(refused),
                        "{author} {mode} {op}: {e}"
                    );
                }
            }
        }
    }
}

/// A tracked deletion of a row, or a table, whose rows are already deleted
/// changes nothing more, as paragraph.delete of a deleted paragraph.
#[test]
fn track_delete_again() {
    let body =
        table(&[row("0000000A", "a"), row("0000000B", "b")]) + &para("0000000C", "", &run("c"));
    for op in [
        r#"{"op":"row.delete","at":"table:1/row:2","count":1}"#,
        r#"{"op":"table.delete","at":"table:1"}"#,
    ] {
        again(&body, op);
    }
}

/// Deleting a paragraph again never takes the paragraph before it into an
/// empty paragraph nobody deleted.
#[test]
fn track_delete_keeps_live_empty() {
    let body = para("0000000A", "", &run("a"))
        + &para("0000000B", "", &run("b"))
        + &para("0000000C", "", "");
    again(&body, r#"{"op":"paragraph.delete","at":["0000000B"]}"#);
}

/// again fails unless tracked op, applied a second time, changes nothing.
fn again(body: &str, op: &str) {
    let [once, twice] =
        [1, 2].map(|n| main_xml(&apply_steps(body, TRACK, &vec![op.to_string(); n]).1));
    assert_eq!(twice, once, "{op} again changed the document");
}

/// The tail of a deletion follows later edits of the paragraph whose
/// properties it took, also those the schema table does not list: Word's
/// w15:collapsed of a collapsed heading, and a misplaced element.
#[test]
fn a_tail_takes_unlisted_properties() {
    const COLLAPSED: &str =
        r#"<w15:collapsed xmlns:w15="http://schemas.microsoft.com/office/word/2012/wordml"/>"#;
    for odd in [COLLAPSED, "<w:tcPr/>"] {
        let (_dir, src) = write_docx(&format!(
            r#"<w:p w14:paraId="0000000A"><w:pPr><w:jc w:val="right"/>{odd}</w:pPr><w:r><w:t>a</w:t></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:t>b</w:t></w:r></w:p>"#
        ));
        let dir = laws::TempDir::new();
        let (deleted, out) = (dir.file("deleted.docx"), dir.file("out.docx"));
        let delete = r#"[{"op":"paragraph.delete","at":"0000000B"}]"#;
        run_plan(&src, &deleted, TRACK, delete).unwrap();
        for op in [
            r#"{"op":"paragraph.format","at":"0000000A","alignment":"center"}"#,
            r#"{"op":"paragraph.replace","at":"0000000A","html":"<p style=\"text-align:center\">new</p>"}"#,
        ] {
            run_plan(&deleted, &out, TRACK, &format!("[{op}]"))
                .unwrap_or_else(|e| panic!("{odd} {op}: {e}"));
            let xml = main_xml(&out);
            let tail = &xml[xml.find("0000000B").unwrap()..];
            let props = &tail[..tail.find("<w:pPrChange").unwrap()];
            assert!(
                props.contains(r#"<w:jc w:val="center"/>"#) && props.matches(odd).count() == 1,
                "{op}: {tail}"
            );
        }
    }
}
