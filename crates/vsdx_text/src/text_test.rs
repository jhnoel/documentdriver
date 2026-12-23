//! The leaf tests of the Go package: parse, plain, render, parse_html
//! and renumber.
use crate::*;
use ooxml_tree::Node;

/// t is a text run under Character row cp.
fn t(cp: i64, text: &str) -> Run {
    fld(cp, text, -1)
}

/// br is a break run.
fn br(cp: i64) -> Run {
    Run {
        br: true,
        ..t(cp, "")
    }
}

/// fld is a field run of Field row field.
fn fld(cp: i64, text: &str, field: i64) -> Run {
    Run {
        cp,
        text: text.into(),
        field,
        ..Run::default()
    }
}

/// field_ref is a field placeholder read from HTML.
fn field_ref(cp: i64, text: &str, r: &str) -> Run {
    Run {
        ref_: r.into(),
        ..t(cp, text)
    }
}

/// p is a paragraph.
fn p(pp: i64, runs: &[Run]) -> Para {
    Para {
        pp,
        runs: runs.to_vec(),
    }
}

/// body is a text body.
fn body(paras: &[Para], terminated: bool) -> Body {
    Body {
        paras: paras.to_vec(),
        terminated,
    }
}

/// formats builds the rows' formats.
fn formats(char: &[(i64, CharFormat)], para: &[(i64, ParaFormat)]) -> Formats {
    Formats {
        char: char.iter().cloned().collect(),
        para: para.iter().cloned().collect(),
    }
}

/// root parses src and returns its root element.
fn root(src: String) -> Node {
    ooxml_tree::parse_string(src.leak())
        .unwrap()
        .root()
        .unwrap()
}

/// The chunk T1 rows: the body, its plain text and the skipped count.
#[test]
fn parse_rows() {
    let full = "a".repeat(MAX_TEXT as usize);
    let cut = format!("<Text>{}</Text>", "a".repeat(2 << 20));
    let rows: Vec<(&str, Body, &str, i64)> = vec![
        // plain
        (
            "<Text>Hello</Text>",
            body(&[p(-1, &[t(-1, "Hello")])], false),
            "Hello",
            0,
        ),
        // markers and field
        (
            "<Text><cp IX='0'/>Title<cp IX='1'/> red\n<pp IX='1'/>second <fld IX='0'>3</fld></Text>",
            body(
                &[
                    p(-1, &[t(0, "Title"), t(1, " red")]),
                    p(1, &[t(1, "second "), fld(1, "3", 0)]),
                ],
                false,
            ),
            "Title red\nsecond 3",
            0,
        ),
        // terminated
        (
            "<Text>A\n</Text>",
            body(&[p(-1, &[t(-1, "A")])], true),
            "A",
            0,
        ),
        // terminated with empty paragraph
        (
            "<Text>A\n\n</Text>",
            body(&[p(-1, &[t(-1, "A")]), p(-1, &[])], true),
            "A\n",
            0,
        ),
        // terminated with cp
        (
            "<Text><cp IX='0'/>Hello\n</Text>",
            body(&[p(-1, &[t(0, "Hello")])], true),
            "Hello",
            0,
        ),
        // line break
        (
            "<Text>a\u{2028}b</Text>",
            body(&[p(-1, &[t(-1, "a"), br(-1), t(-1, "b")])], false),
            "a\nb",
            0,
        ),
        // newlines and line breaks
        (
            "<Text>a\nb\u{2028}c\n\u{2028}</Text>",
            body(
                &[
                    p(-1, &[t(-1, "a")]),
                    p(-1, &[t(-1, "b"), br(-1), t(-1, "c")]),
                    p(-1, &[br(-1)]),
                ],
                false,
            ),
            "a\nb\nc\n\n",
            0,
        ),
        // three newlines
        (
            "<Text>\n\n\n</Text>",
            body(&[p(-1, &[]), p(-1, &[]), p(-1, &[])], true),
            "\n\n",
            0,
        ),
        // two line breaks
        (
            "<Text>\u{2028}\u{2028}</Text>",
            body(&[p(-1, &[br(-1), br(-1)])], false),
            "\n\n",
            0,
        ),
        // tab
        (
            "<Text>a\tb</Text>",
            body(&[p(-1, &[t(-1, "a\tb")])], false),
            "a\tb",
            0,
        ),
        // empty
        ("<Text/>", body(&[], false), "", 0),
        // paragraph row
        (
            "<Text><pp IX='2'/>x</Text>",
            body(&[p(2, &[t(-1, "x")])], false),
            "x",
            0,
        ),
        // bad ix and unknown element
        (
            "<Text><cp IX='x'/>a<foo/>b</Text>",
            body(&[p(-1, &[t(-1, "ab")])], false),
            "ab",
            2,
        ),
        // tab marker is not a boundary
        (
            "<Text><tp IX='0'/>a</Text>",
            body(&[p(-1, &[t(-1, "a")])], false),
            "a",
            0,
        ),
        // cut at MAX_TEXT
        (&cut, body(&[p(-1, &[t(-1, &full)])], false), &full, 1),
    ];
    for (src, want, text, want_skip) in rows {
        let (got, skipped) = parse(root(src.to_string()));
        assert!(got == want, "parse({:.80})", src);
        assert!(plain(&got) == text, "plain({:.80})", src);
        assert_eq!(skipped, want_skip, "skipped of {:.80}", src);
    }
}

/// The chunk T2 rows, for shape page0/s5 unless a row says otherwise.
fn render_rows() -> Vec<(Body, Formats, &'static str, &'static str)> {
    vec![
        // plain
        (
            body(&[p(-1, &[t(-1, "Hello")])], false),
            formats(&[], &[]),
            "page0/s5",
            "<p>Hello</p>",
        ),
        // bold cp0
        (
            body(&[p(-1, &[t(0, "Hello")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "on".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            "<p><b>Hello</b></p>",
        ),
        // bold row0 before any cp
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "on".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            "<p><b>x</b></p>",
        ),
        // bold italic size color
        (
            body(&[p(-1, &[t(0, "Hi")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "on".into(),
                        italic: "on".into(),
                        size: "12".into(),
                        color: "#FF0000".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><b><i><span style="font-size:12pt;color:#FF0000" data-color="#FF0000">Hi</span></i></b></p>"##,
        ),
        // color alone
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        color: "#00FF00".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="color:#00FF00" data-color="#00FF00">x</span></p>"##,
        ),
        // bold off
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "off".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="font-weight:normal">x</span></p>"##,
        ),
        // para align pp0
        (
            body(&[p(0, &[t(-1, "x")])], false),
            formats(
                &[],
                &[(
                    0,
                    ParaFormat {
                        align: "center".into(),
                        ..ParaFormat::default()
                    },
                )],
            ),
            "page0/s5",
            r##"<p style="text-align:center">x</p>"##,
        ),
        // para align pp minus1
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[],
                &[(
                    0,
                    ParaFormat {
                        align: "center".into(),
                        ..ParaFormat::default()
                    },
                )],
            ),
            "page0/s5",
            r##"<p style="text-align:center">x</p>"##,
        ),
        // bullet second paragraph
        (
            body(&[p(-1, &[t(-1, "A")]), p(1, &[t(-1, "B")])], false),
            formats(
                &[],
                &[(
                    1,
                    ParaFormat {
                        bullet: true,
                        ..ParaFormat::default()
                    },
                )],
            ),
            "page0/s5",
            "<p>A</p><ul><li>B</li></ul>",
        ),
        // bullet char
        (
            body(&[p(1, &[t(-1, "B")])], false),
            formats(
                &[],
                &[(
                    1,
                    ParaFormat {
                        bullet: true,
                        bullet_char: "•".into(),
                        ..ParaFormat::default()
                    },
                )],
            ),
            "page0/s5",
            r##"<ul><li data-char="•">B</li></ul>"##,
        ),
        // break
        (
            body(&[p(-1, &[t(-1, "a"), br(-1), t(-1, "b")])], false),
            formats(&[], &[]),
            "page0/s5",
            "<p>a<br/>b</p>",
        ),
        // escaped text
        (
            body(&[p(-1, &[t(-1, "a<b&c")])], false),
            formats(&[], &[]),
            "page0/s5",
            "<p>a&lt;b&amp;c</p>",
        ),
        // field
        (
            body(&[p(-1, &[t(-1, "Page "), fld(-1, "3", 0)])], false),
            formats(&[], &[]),
            "page0/s5",
            r##"<p>Page <opaque data-ref="page0/s5/field:1" data-kind="field" data-text="3"></opaque></p>"##,
        ),
        // second field
        (
            body(&[p(-1, &[fld(-1, "3", 0), fld(-1, "4", 1)])], false),
            formats(&[], &[]),
            "page0/s5",
            r##"<p><opaque data-ref="page0/s5/field:1" data-kind="field" data-text="3"></opaque><opaque data-ref="page0/s5/field:2" data-kind="field" data-text="4"></opaque></p>"##,
        ),
        // empty body
        (body(&[], false), formats(&[], &[]), "page0/s5", ""),
        // font and size
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        font: "Arial".into(),
                        size: "10.5".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="font-size:10.5pt;font-family:'Arial'">x</span></p>"##,
        ),
        // equal formats merge
        (
            body(&[p(-1, &[t(0, "a"), t(1, "b")])], false),
            formats(
                &[(0, CharFormat::default()), (1, CharFormat::default())],
                &[],
            ),
            "page0/s5",
            "<p>ab</p>",
        ),
        // para margins
        (
            body(&[p(0, &[t(-1, "x")])], false),
            formats(
                &[],
                &[(
                    0,
                    ParaFormat {
                        margin_left: "18pt".into(),
                        indent: "-18pt".into(),
                        space_before: "6pt".into(),
                        ..ParaFormat::default()
                    },
                )],
            ),
            "page0/s5",
            r##"<p style="margin-top:6pt;margin-left:18pt;text-indent:-18pt">x</p>"##,
        ),
        // underline strike
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        underline: "on".into(),
                        strike: "on".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            "<p><u><s>x</s></u></p>",
        ),
        // font quote
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        font: "O'Neil".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="font-family:'O\'Neil'">x</span></p>"##,
        ),
        // italic off
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        italic: "off".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="font-style:normal">x</span></p>"##,
        ),
        // underline off
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        underline: "off".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="text-decoration:none">x</span></p>"##,
        ),
        // strike off
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        strike: "off".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="text-decoration:none">x</span></p>"##,
        ),
        // equal formatted runs merge
        (
            body(&[p(-1, &[t(0, "a"), t(1, "b")])], false),
            formats(
                &[
                    (
                        0,
                        CharFormat {
                            bold: "on".into(),
                            ..CharFormat::default()
                        },
                    ),
                    (
                        1,
                        CharFormat {
                            bold: "on".into(),
                            ..CharFormat::default()
                        },
                    ),
                ],
                &[],
            ),
            "page0/s5",
            "<p><b>ab</b></p>",
        ),
        // consecutive bullets group
        (
            body(
                &[
                    p(1, &[t(-1, "A")]),
                    p(1, &[t(-1, "B")]),
                    p(-1, &[t(-1, "C")]),
                ],
                false,
            ),
            formats(
                &[],
                &[(
                    1,
                    ParaFormat {
                        bullet: true,
                        ..ParaFormat::default()
                    },
                )],
            ),
            "page0/s5",
            "<ul><li>A</li><li>B</li></ul><p>C</p>",
        ),
        // empty paragraph
        (
            body(&[p(-1, &[t(-1, "A")]), p(-1, &[])], false),
            formats(&[], &[]),
            "page0/s5",
            "<p>A</p><p></p>",
        ),
        // para styles order
        (
            body(&[p(0, &[t(-1, "x")])], false),
            formats(
                &[],
                &[(
                    0,
                    ParaFormat {
                        align: "right".into(),
                        line_height: "120%".into(),
                        space_before: "6pt".into(),
                        space_after: "3pt".into(),
                        margin_left: "18pt".into(),
                        margin_right: "9pt".into(),
                        indent: "-18pt".into(),
                        ..ParaFormat::default()
                    },
                )],
            ),
            "page0/s5",
            r##"<p style="text-align:right;line-height:120%;margin-top:6pt;margin-bottom:3pt;margin-left:18pt;margin-right:9pt;text-indent:-18pt">x</p>"##,
        ),
        // char styles order
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "off".into(),
                        italic: "off".into(),
                        underline: "off".into(),
                        size: "12".into(),
                        color: "#00FF00".into(),
                        font: "Arial".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="font-weight:normal;font-style:normal;text-decoration:none;font-size:12pt;color:#00FF00;font-family:'Arial'" data-color="#00FF00">x</span></p>"##,
        ),
        // field is bare under a format
        (
            body(&[p(-1, &[fld(0, "3", 0)])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        size: "10".into(),
                        font: "Arial".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><opaque data-ref="page0/s5/field:1" data-kind="field" data-text="3"></opaque></p>"##,
        ),
        // font backslash
        (
            body(&[p(-1, &[t(-1, "x")])], false),
            formats(
                &[(
                    0,
                    CharFormat {
                        font: "a\\b".into(),
                        ..CharFormat::default()
                    },
                )],
                &[],
            ),
            "page0/s5",
            r##"<p><span style="font-family:'a\\b'">x</span></p>"##,
        ),
        // v7 golden
        (
            body(
                &[
                    p(0, &[t(0, "Title"), t(1, " red")]),
                    p(1, &[t(2, "item"), br(2), t(2, "two\tend "), fld(2, "3", 0)]),
                ],
                true,
            ),
            formats(
                &[
                    (0, CharFormat::default()),
                    (
                        1,
                        CharFormat {
                            bold: "on".into(),
                            color: "#FF0000".into(),
                            ..CharFormat::default()
                        },
                    ),
                    (
                        2,
                        CharFormat {
                            size: "10".into(),
                            font: "Arial".into(),
                            ..CharFormat::default()
                        },
                    ),
                ],
                &[
                    (
                        0,
                        ParaFormat {
                            align: "left".into(),
                            ..ParaFormat::default()
                        },
                    ),
                    (
                        1,
                        ParaFormat {
                            bullet: true,
                            bullet_char: "•".into(),
                            margin_left: "18pt".into(),
                            indent: "-18pt".into(),
                            ..ParaFormat::default()
                        },
                    ),
                ],
            ),
            "page0/s1",
            "<p style=\"text-align:left\">Title<b><span style=\"color:#FF0000\" data-color=\"#FF0000\"> red</span></b></p><ul><li style=\"margin-left:18pt;text-indent:-18pt\" data-char=\"•\"><span style=\"font-size:10pt;font-family:'Arial'\">item</span><br/><span style=\"font-size:10pt;font-family:'Arial'\">two\tend </span><opaque data-ref=\"page0/s1/field:1\" data-kind=\"field\" data-text=\"3\"></opaque></li></ul>",
        ),
    ]
}

#[test]
fn render_table() {
    for (b, f, shape, want) in render_rows() {
        assert_eq!(render(&b, &f, shape), want);
    }
}

/// parse_html of what render writes shows the same text and, without
/// fields (which it leaves unresolved), renders to the same HTML.
#[test]
fn parse_html_round_trip() {
    for (b, _, shape, want) in render_rows() {
        let (got, f) = parse_html(want).unwrap();
        assert!(got.terminated);
        assert_eq!(plain(&got), plain(&b), "{want}");
        if got
            .paras
            .iter()
            .all(|p| p.runs.iter().all(|r| r.ref_.is_empty()))
        {
            assert_eq!(render(&got, &f, shape), want);
        }
    }
}

/// parse_html's exact rows: numbered from 0 in first use, with an empty
/// row 0 when an unformatted paragraph or run stands beside a formatted
/// one.
#[test]
fn parse_html_rows() {
    let rows: Vec<(&str, Body, Formats)> = vec![
        // plain
        (
            "<p>Hello</p>",
            body(&[p(0, &[t(0, "Hello")])], true),
            formats(&[(0, CharFormat::default())], &[(0, ParaFormat::default())]),
        ),
        // formatted only
        (
            "<p><b>Hello</b></p>",
            body(&[p(0, &[t(0, "Hello")])], true),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "on".into(),
                        ..CharFormat::default()
                    },
                )],
                &[(0, ParaFormat::default())],
            ),
        ),
        // mixed runs reserve empty row 0
        (
            "<p><b>A</b> b</p>",
            body(&[p(0, &[t(1, "A"), t(0, " b")])], true),
            formats(
                &[
                    (0, CharFormat::default()),
                    (
                        1,
                        CharFormat {
                            bold: "on".into(),
                            ..CharFormat::default()
                        },
                    ),
                ],
                &[(0, ParaFormat::default())],
            ),
        ),
        // mixed paragraphs reserve empty row 0
        (
            r##"<p>A</p><p style="text-align:center">B</p>"##,
            body(&[p(0, &[t(0, "A")]), p(1, &[t(0, "B")])], true),
            formats(
                &[(0, CharFormat::default())],
                &[
                    (0, ParaFormat::default()),
                    (
                        1,
                        ParaFormat {
                            align: "center".into(),
                            ..ParaFormat::default()
                        },
                    ),
                ],
            ),
        ),
        // bullet
        (
            "<p>A</p><ul><li>B</li></ul>",
            body(&[p(0, &[t(0, "A")]), p(1, &[t(0, "B")])], true),
            formats(
                &[(0, CharFormat::default())],
                &[
                    (0, ParaFormat::default()),
                    (
                        1,
                        ParaFormat {
                            bullet: true,
                            ..ParaFormat::default()
                        },
                    ),
                ],
            ),
        ),
        // break
        (
            "<p>a<br/>b</p>",
            body(&[p(0, &[t(0, "a"), br(0), t(0, "b")])], true),
            formats(&[(0, CharFormat::default())], &[(0, ParaFormat::default())]),
        ),
        // off forms
        (
            r##"<p><span style="font-weight:normal;font-style:normal;text-decoration:none;font-size:12pt;color:#00FF00;font-family:'Arial'">x</span></p>"##,
            body(&[p(0, &[t(0, "x")])], true),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "off".into(),
                        italic: "off".into(),
                        underline: "off".into(),
                        strike: "off".into(),
                        size: "12".into(),
                        color: "#00FF00".into(),
                        font: "Arial".into(),
                    },
                )],
                &[(0, ParaFormat::default())],
            ),
        ),
        // nested formats
        (
            r##"<p><b><i><span style="font-size:12pt;color:#FF0000">Hi</span></i></b></p>"##,
            body(&[p(0, &[t(0, "Hi")])], true),
            formats(
                &[(
                    0,
                    CharFormat {
                        bold: "on".into(),
                        italic: "on".into(),
                        size: "12".into(),
                        color: "#FF0000".into(),
                        ..CharFormat::default()
                    },
                )],
                &[(0, ParaFormat::default())],
            ),
        ),
        // empty paragraph
        (
            "<p></p>",
            body(&[p(0, &[])], true),
            formats(&[], &[(0, ParaFormat::default())]),
        ),
        // empty
        ("", body(&[], true), formats(&[], &[])),
        // keep second field ref
        (
            r##"<p>a <opaque data-ref="page0/s5/field:2" data-kind="field" data-text="x"></opaque></p>"##,
            body(
                &[p(0, &[t(0, "a "), field_ref(0, "x", "page0/s5/field:2")])],
                true,
            ),
            formats(&[(0, CharFormat::default())], &[(0, ParaFormat::default())]),
        ),
        // keep refs in written order
        (
            r##"<p><opaque data-ref="page0/s5/field:2" data-kind="field" data-text="b"></opaque><opaque data-ref="page0/s5/field:1" data-kind="field" data-text="a"></opaque></p>"##,
            body(
                &[p(
                    0,
                    &[
                        field_ref(0, "b", "page0/s5/field:2"),
                        field_ref(0, "a", "page0/s5/field:1"),
                    ],
                )],
                true,
            ),
            formats(&[(0, CharFormat::default())], &[(0, ParaFormat::default())]),
        ),
        // escaped font quote
        (
            r##"<p><span style="font-family:'O\'Neil'">x</span></p>"##,
            body(&[p(0, &[t(0, "x")])], true),
            formats(
                &[(
                    0,
                    CharFormat {
                        font: "O'Neil".into(),
                        ..CharFormat::default()
                    },
                )],
                &[(0, ParaFormat::default())],
            ),
        ),
        // negative indent
        (
            r##"<p style="text-indent:-18pt">x</p>"##,
            body(&[p(0, &[t(0, "x")])], true),
            formats(
                &[(0, CharFormat::default())],
                &[(
                    0,
                    ParaFormat {
                        indent: "-18pt".into(),
                        ..ParaFormat::default()
                    },
                )],
            ),
        ),
        // percent line height
        (
            r##"<p style="line-height:120%">x</p>"##,
            body(&[p(0, &[t(0, "x")])], true),
            formats(
                &[(0, CharFormat::default())],
                &[(
                    0,
                    ParaFormat {
                        line_height: "120%".into(),
                        ..ParaFormat::default()
                    },
                )],
            ),
        ),
        // agree with lower-case color
        (
            r##"<p><span style="color:#ff0000" data-color="#FF0000">r</span></p>"##,
            body(&[p(0, &[t(0, "r")])], true),
            formats(
                &[(
                    0,
                    CharFormat {
                        color: "#FF0000".into(),
                        ..CharFormat::default()
                    },
                )],
                &[(0, ParaFormat::default())],
            ),
        ),
        // alone lower-case
        (
            r##"<p><span data-color="#00ff00">g</span></p>"##,
            body(&[p(0, &[t(0, "g")])], true),
            formats(
                &[(
                    0,
                    CharFormat {
                        color: "#00FF00".into(),
                        ..CharFormat::default()
                    },
                )],
                &[(0, ParaFormat::default())],
            ),
        ),
        // agree with font-size
        (
            r##"<p><span style="font-size:12pt;color:#FF0000" data-color="#ff0000">x</span></p>"##,
            body(&[p(0, &[t(0, "x")])], true),
            formats(
                &[(
                    0,
                    CharFormat {
                        size: "12".into(),
                        color: "#FF0000".into(),
                        ..CharFormat::default()
                    },
                )],
                &[(0, ParaFormat::default())],
            ),
        ),
    ];
    for (html, want, want_formats) in rows {
        let (got, f) = parse_html(html).unwrap();
        assert_eq!(got, want, "{html}");
        assert_eq!(f, want_formats, "{html}");
    }
}

/// HTML outside the grammar is refused, naming the element or attribute.
#[test]
fn parse_html_refusals() {
    let rows = [
        (
            r##"<p><span style="font-family:Arial,Calibri">x</span></p>"##,
            "font-family",
        ),
        (
            r##"<p><span style="font-size:-1pt">x</span></p>"##,
            "font-size",
        ),
        (r##"<p style="margin-left:1e3pt">x</p>"##, "margin-left"),
        (r##"<a href="x">a</a>"##, "<a>"),
        ("<ol><li>x</li></ol>", "<ol>"),
        (r##"<p data-level="1">x</p>"##, "data-level"),
        (r##"<p><span style="color:red">x</span></p>"##, "color"),
        (r##"<span style="color:red">x</span>"##, "color"),
        (r##"<p>a<span style="font-size:12pt">"##, "span"),
        ("<div>x</div>", "<div>"),
        (r##"<p class="x">x</p>"##, "class"),
        (r##"<p style="color:red">x</p>"##, "color"),
        (
            r##"<p><span style="letter-spacing:1pt">x</span></p>"##,
            "letter-spacing",
        ),
        (
            r##"<p><span style="font-size:12px">x</span></p>"##,
            "font-size",
        ),
        (r##"<p style="text-align:middle">x</p>"##, "text-align"),
        (
            r##"<p><span style="font-weight:heavy">x</span></p>"##,
            "font-weight",
        ),
        (r##"<p data-char="x">y</p>"##, "data-char"),
        (
            r##"<p><opaque data-ref="x" data-kind="field" data-text="3"></opaque></p>"##,
            "data-ref",
        ),
        (
            r##"<p><opaque data-ref="page0/s5/field:1" data-kind="other" data-text="3"></opaque></p>"##,
            "data-kind",
        ),
        ("<li>x</li>", "<li>"),
        ("x<p>y</p>", "beside block"),
        ("<ul></ul>", "<ul>"),
        (r##"<p>a<br data-x="1"/></p>"##, "data-x"),
        (r##"<p><span title="t">x</span></p>"##, "title"),
        (
            r##"<p><span style="color:#FF0000" data-color="#00FF00">x</span></p>"##,
            "data-color",
        ),
        (
            r##"<p><span data-color="accent1 #4472C4">x</span></p>"##,
            "data-color",
        ),
        (
            r##"<p><span data-color="accent1">x</span></p>"##,
            "data-color",
        ),
        (r##"<p><span data-color="#?">x</span></p>"##, "data-color"),
        (
            r##"<p><span data-color="#FF0000 lumMod=50000">x</span></p>"##,
            "data-color",
        ),
        (r##"<p><span data-color="red">x</span></p>"##, "data-color"),
        (r##"<p><span data-color="">x</span></p>"##, "data-color"),
        (r##"<p><b data-color="#FF0000">x</b></p>"##, "data-color"),
        (
            r#"<p><opaque data-ref="page0/s5/field:0" data-kind="field" data-text="x"></opaque></p>"#,
            "want a field address",
        ),
        (
            r#"<p><opaque data-ref="page0/s5" data-kind="field" data-text="x"></opaque></p>"#,
            "want a field address",
        ),
        (
            r#"<p><span style="font-size:0.5pt">x</span></p>"#,
            "font-size below 1pt: Visio's minimum",
        ),
        (
            r#"<p><span style="font-size:0pt">x</span></p>"#,
            "font-size below 1pt: Visio's minimum",
        ),
    ];
    for (html, want) in rows {
        let err = parse_html(html).expect_err(html).to_string();
        assert!(err.contains(want), "{html}: {err}; want {want}");
    }
}

/// Characters XML cannot store are refused, the edges of the class are not.
#[test]
fn storable_characters() {
    for r in (0..0x20).chain([0xFFFE, 0xFFFF]).filter_map(char::from_u32) {
        let ok = matches!(r, '\t' | '\n' | '\r');
        assert_eq!(check_storable(&format!("a{r}b")).is_ok(), ok, "{r:?}");
    }
    for r in [
        '\u{20}',
        '\u{7F}',
        '\u{85}',
        '\u{D7FF}',
        '\u{E000}',
        '\u{FFFD}',
        '\u{10000}',
        '\u{1F600}',
        '\u{10FFFF}',
    ] {
        assert!(check_storable(&format!("a{r}b")).is_ok(), "{r:?}");
    }
    let err = check_storable("a\u{1}b").unwrap_err();
    assert_eq!(
        err.to_string(),
        "text: character U+0001 cannot be stored in XML"
    );
}

/// Rand is a small xorshift generator for the property test.
struct Rand(u64);

impl Rand {
    /// next returns a value in 0..n.
    fn next(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 % n as u64) as usize
    }
}

/// random_text returns a body with random row references (including -1
/// and rows reused out of order) and formats for some of the rows.
fn random_text(r: &mut Rand) -> (Body, Formats) {
    let on = || "on".to_string();
    let chars = [
        CharFormat::default(),
        CharFormat {
            bold: on(),
            ..CharFormat::default()
        },
        CharFormat {
            italic: on(),
            ..CharFormat::default()
        },
        CharFormat {
            size: "20".into(),
            ..CharFormat::default()
        },
        CharFormat {
            bold: on(),
            size: "20".into(),
            ..CharFormat::default()
        },
    ];
    let paras = [
        ParaFormat::default(),
        ParaFormat {
            align: "left".into(),
            ..ParaFormat::default()
        },
        ParaFormat {
            bullet: true,
            ..ParaFormat::default()
        },
        ParaFormat {
            space_after: "6pt".into(),
            ..ParaFormat::default()
        },
    ];
    let mut f = Formats::default();
    for ix in 0..4 {
        if r.next(3) > 0 {
            f.char.insert(ix, chars[r.next(chars.len())].clone());
        }
        if r.next(3) > 0 {
            f.para.insert(ix, paras[r.next(paras.len())].clone());
        }
    }
    let mut b = Body::default();
    for i in 0..1 + r.next(4) {
        let mut para = p(r.next(5) as i64 - 1, &[]);
        for k in 0..r.next(5) {
            let cp = r.next(5) as i64 - 1;
            para.runs.push(if r.next(6) == 0 {
                br(cp)
            } else {
                t(cp, &format!("r{i}{k}"))
            });
        }
        b.paras.push(para);
    }
    b.terminated = r.next(2) == 0;
    (b, f)
}

/// Every run keeps its text and format; cp and pp values run 0, 1, 2...
/// in text order, a new one exactly where the format changes; renumber
/// of its own output changes nothing, and the HTML is the same.
#[test]
fn renumber_property() {
    let mut r = Rand(0x9e3779b97f4a7c15);
    for i in 0..2000 {
        let (b, f) = random_text(&mut r);
        let (nb, nf) = renumber(&b, &f);
        let (mut last_cp, mut last_pp) = (-1, -1);
        let (mut last_char, mut last_para) = (CharFormat::default(), ParaFormat::default());
        for (old, new) in b.paras.iter().zip(&nb.paras) {
            let want = para_format(&f, old.pp);
            assert_eq!(nf.para[&new.pp], want, "case {i}");
            let step = i64::from(last_pp == -1 || want != last_para);
            assert_eq!(new.pp, last_pp + step, "case {i}");
            (last_pp, last_para) = (new.pp, want);
            for (run, nr) in old.runs.iter().zip(&new.runs) {
                assert_eq!((&nr.text, nr.br), (&run.text, run.br), "case {i}");
                let want = char_format(&f, run.cp);
                assert_eq!(nf.char[&nr.cp], want, "case {i}");
                let step = i64::from(last_cp == -1 || want != last_char);
                assert_eq!(nr.cp, last_cp + step, "case {i}");
                (last_cp, last_char) = (nr.cp, want);
            }
        }
        assert_eq!(
            (nf.char.len() as i64, nf.para.len() as i64),
            (last_cp + 1, last_pp + 1),
            "case {i}"
        );
        assert_eq!(renumber(&nb, &nf), (nb.clone(), nf.clone()), "case {i}");
        assert_eq!(render(&nb, &nf, "s"), render(&b, &f, "s"), "case {i}");
    }
}
