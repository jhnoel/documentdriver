//! The round-trip laws of create, on one document per family:
//!
//!   - read(create(html)) reads back the content html asks for;
//!   - create(read(doc)) round-trips: the markup read shows for a created
//!     document, sent to create, makes a document that reads the same,
//!     addresses aside (paragraph ids are fresh in a new document).
use crate::build;
use crate::scaling_test::png_url;
use std::rc::Rc;

/// markup_of is read's markup of a document.
fn markup_of(doc: &[u8]) -> String {
    let opt = docx_read::Options {
        equation: Some(Rc::new(|n: ooxml_tree::Node| docx_math::omml_to_la_te_x(n))),
        ..Default::default()
    };
    match docx_read::read(doc, "document", "", &opt)
        .unwrap()
        .object()
        .get("markup")
    {
        Some(gostd::json::Value::String(m)) => m.to_string(),
        m => panic!("read has no markup: {m:?}"),
    }
}

/// same_content is markup without the paragraph addresses read writes: an
/// id, and the paragraph part of a data-ref.
fn same_content(m: &str) -> String {
    let hex8 = |s: &str| {
        s.len() >= 8
            && s.as_bytes()[..8]
                .iter()
                .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(b))
    };
    let mut out = String::new();
    for (i, piece) in m.split(" id=\"").enumerate() {
        match piece.get(8..).and_then(|rest| rest.strip_prefix('"')) {
            Some(rest) if i > 0 && hex8(piece) => out += rest,
            _ if i > 0 => out = out + " id=\"" + piece,
            _ => out += piece,
        }
    }
    let pieces: Vec<&str> = out.split("data-ref=\"").collect();
    let bare = |p: &&str| {
        if hex8(p) && p[8..].starts_with('/') {
            p[9..].to_string()
        } else {
            p.to_string()
        }
    };
    pieces[0].to_string()
        + &pieces[1..]
            .iter()
            .map(|p| format!("data-ref=\"{}", bare(p)))
            .collect::<String>()
}

/// created creates a document from html, which passes the created-file
/// gate and is the same bytes every time.
fn created(html: &str) -> Vec<u8> {
    let out = build(html).unwrap_or_else(|e| panic!("create {html:.80}: {e}"));
    docx_integrity::gate_created(&out).unwrap_or_else(|e| panic!("gate: {e}"));
    assert_eq!(out, build(html).unwrap(), "create is not deterministic");
    out
}

/// round_trip checks both laws on html and returns read's markup of
/// create(html): every want is shown, and the markup sent back to create
/// reads the same.
fn round_trip(html: &str, want: &[&str]) -> String {
    let m = markup_of(&created(html));
    for w in want {
        assert!(m.contains(w), "read(create(html)) has no {w}:\n{m}");
    }
    let again = markup_of(&created(&m));
    assert_eq!(
        same_content(&again),
        same_content(&m),
        "create(read(doc)) reads differently"
    );
    m
}

#[test]
fn inline_content() {
    let html = r#"<h1>Title <i>here</i></h1>
<p>Plain <b>bold</b> and <a href="https://example.com/x">a link</a>, area <equation display="inline">x^2</equation>.</p>
<p class="Quote" style="text-align:center">Quoted<br/>line&#9;tab</p>
<h3>Page <page-number></page-number> of <page-count></page-count></h3>
<p><equation display="block">a+b</equation></p>"#;
    round_trip(
        html,
        &[
            "<h1 ",
            "<b>bold</b>",
            "https://example.com/x",
            "x^{2}",
            "Quote",
            "<h3 ",
            "PAGE",
            "a+b",
        ],
    );
    round_trip(
        r#"<p><span style="color:#FF0000;font-size:20pt;"><br></span></p>"#,
        &[r#"style="color:#FF0000;"#],
    );
}

#[test]
fn tables() {
    let html = r##"<p>before</p>
<table style="width:100%;margin-left:auto;margin-right:auto;border-top:0.5pt solid #000000;"><thead>
<tr style="height:20pt;break-inside:avoid;"><th colspan="2" style="background-color:#FFEE00;vertical-align:middle;"><b>wide</b></th><td rowspan="2">tall</td></tr>
</thead><tbody>
<tr><td>a <a href="https://example.com/">link</a></td><td style="width:72pt;padding-left:5.4pt;"><p class="Quote">b<br>c</p><p>d</p></td></tr>
<tr><td><table><tr><td>nested</td></tr></table></td><td><ul><li>one</li><li>two</li></ul></td></tr>
</tbody></table>
<p>after</p>"##;
    let m = round_trip(
        html,
        &[
            r##"<table data-table="1" id="table:1" style="width:100%;margin-left:auto;margin-right:auto;border-top:0.5pt solid #000000;">"##,
            r#"<tr id="table:1/row:1" style="break-inside:avoid;height:20pt;">"#,
            r##"style="background-color:#FFEE00;vertical-align:middle;" colspan="2">"##,
            r#"<td id="table:1/row:1/cell:2" rowspan="2">"#,
            r#"<td id="table:1/row:2/cell:2" style="width:72pt;padding-left:5.4pt;">"#,
            r#"data-style="Quote">b<br>c</p>"#,
            r#"href="https://example.com/""#,
            r#"<table id="table:2" style="width:auto;">"#,
            "nested",
            r#"<ul data-list="1""#,
            "two",
            "after</p>",
        ],
    );
    assert_eq!(m.matches("<tr ").count(), 4, "{m}");
    // A table ending the document is followed by an empty paragraph.
    let m = round_trip("<table><tr><td>x</td></tr></table>", &[]);
    assert!(
        m.split_once("</tbody></table>\n<p id=\"")
            .is_some_and(|(_, p)| p.ends_with("></p>\n</section>")),
        "{m}"
    );
}

/// Two tables in a row, in the body or in a cell, get an empty paragraph
/// between them, as Word shows tables that touch as one; tables with a
/// paragraph between them get no other.
#[test]
fn tables_in_a_row() {
    let t = "<table><tr><td>x</td></tr></table>";
    let paragraphs = |html: &str| round_trip(html, &[]).matches("<p id=").count();
    let one = paragraphs(&format!("{t}<p>end</p>"));
    assert_eq!(paragraphs(&format!("{t}{t}<p>end</p>")), 2 * one);
    assert_eq!(paragraphs(&format!("{t}<p>mid</p>{t}<p>end</p>")), 2 * one);
    let nested = |inner: &str| paragraphs(&format!("<table><tr><td>{inner}</td></tr></table>"));
    assert_eq!(nested(&format!("{t}{t}")), nested(t) + 2);
}

#[test]
fn table_css_forms() {
    let four = |v: &str| {
        format!(
            "border-top:{v};border-left:{v};border-bottom:{v};border-right:{v};padding-top:6pt;padding-left:5.4pt;padding-bottom:6pt;padding-right:5.4pt;"
        )
    };
    round_trip(
        r#"<table style="border-collapse:collapse;border:1px solid #000;padding:8px 5.4pt"><tr><th style="border-top:none;border:1pt dashed;padding:6pt 5.4pt;text-align:center"><p>a</p><table><tr><td>b</td></tr></table></th></tr></table>"#,
        &[
            &format!(
                r#"id="table:1" style="width:auto;{}""#,
                four("0.75pt solid #000000")
            ),
            &format!(r#"/cell:1" style="{}""#, four("1pt dashed currentColor")),
            r#"style="text-align:center;">a</p>"#,
            r#"style="text-align:center;">b</p>"#,
        ],
    );
}

/// A table's cellpadding is its default cell padding; its style's padding
/// wins over it.
#[test]
fn table_cellpadding() {
    let side = |v: &str| format!("padding-left:{v};");
    let table = |attrs: &str| format!("<table {attrs}><tr><td>x</td></tr></table>");
    round_trip(&table(r#"cellpadding="8""#), &[&side("6pt")]);
    round_trip(
        &table(r#"style="border:1px solid #000;padding:3pt" cellpadding="8""#),
        &[&side("3pt")],
    );
    for (html, want) in [
        (table(r#"cellpadding="a""#), "number of CSS pixels"),
        (
            "<table><tr><td cellpadding=\"3\">x</td></tr></table>".to_string(),
            "write it on the <table>",
        ),
    ] {
        let err = crate::build(&html).unwrap_err().to_string();
        assert!(err.contains(want), "{html}: {err}");
    }
}

#[test]
fn every_refused_style_is_reported() {
    let err = crate::build(
        r#"<table border="1" style="color:#FF0000"><tr><td style="line-height:2">a</td><td style="line-height:3"><p style="display:flex" dir="rtl">b</p></td></tr></table>"#,
    )
    .unwrap_err();
    let all = err.with_as(crate::Errors::clone).unwrap().0;
    let paths: Vec<_> = all.iter().map(|e| e.path.as_str()).collect();
    assert_eq!(
        paths,
        [
            "html@border",
            "html@style",
            "html@style",
            "html@dir",
            "html@style"
        ],
        "{err}"
    );
}

/// The page's own elements carry nothing but <html>'s language, which is
/// read past.
#[test]
fn attributes_of_the_page() {
    crate::build(r#"<html lang="en"><body><p>a</p></body></html>"#).unwrap();
    for page in [
        r#"<html class="x"><body><p>a</p></body></html>"#,
        r#"<html><body class="x"><p>a</p></body></html>"#,
    ] {
        let err = crate::build(page).unwrap_err();
        let path = err.with_as(|e: &crate::Error| e.path.clone());
        assert_eq!(path.as_deref(), Some("html@class"), "{page}: {err}");
    }
}

/// A comment's marker is refused by the attribute that is one.
#[test]
fn comment_markers_are_refused() {
    for mark in ["data-comment-start", "data-comment-end"] {
        let page = format!(r#"<p>a<span {mark}="1"></span>b</p>"#);
        let err = crate::build(&page).unwrap_err();
        let path = err.with_as(|e: &crate::Error| e.path.clone());
        assert_eq!(path, Some(format!("html@{mark}")), "{page}: {err}");
    }
}

#[test]
fn lists() {
    let html = concat!(
        r#"<ol start="3"><li>a<ol type="a"><li>b</li><li><h2>c</h2></li></ol></li><li>d</li></ol>"#,
        r#"<ul><li>e<ul><li>f<ol type="I"><li>g</li></ol></li></ul></li></ul><p>h</p>"#,
        r#"<ol type="A" start="2"><li>i</li></ol><ol type="i"><li>j</li></ol>"#,
        "<table><tr><td><ol><li>in a cell</li></ol></td></tr></table>"
    );
    let m = round_trip(
        html,
        &[
            r#"<ol data-list="1" data-level="1" start="3" type="1" data-level-text="%1."><li data-marker="3."><p id=""#,
            r#"<ol data-list="1" data-level="2" start="1" type="a" data-level-text="%2."><li data-marker="a."><p id=""#,
            r#"<li data-marker="b."><h2 id=""#,
            r#"<li data-marker="4.">"#,
            r#"<ul data-list="2" data-level="1" data-level-text="•"><li data-marker="•">"#,
            r#"<ul data-list="2" data-level="2" data-level-text="•">"#,
            r#"type="I" data-level-text="%3."><li data-marker="I.">"#,
            r#"start="2" type="A" data-level-text="%1."><li data-marker="B.">"#,
            r#"type="i" data-level-text="%1."><li data-marker="i.">"#,
            "in a cell",
        ],
    );
    assert_eq!(m.matches("<li ").count(), 10, "{m}");
    round_trip(
        "<ol>\n<li>a b\n  <ul>\n<li>\tc <b>d</b>\n</li></ul>\n</li></ol>",
        &[">a b</p>", ">c <b>d</b></p>"],
    );
    assert!(
        build("<ol><li><p>a</p><p>b</p></li></ol>").is_err(),
        "a list item of two paragraphs was accepted"
    );
}

#[test]
fn sections() {
    let html = concat!(
        r#"<section first-page/><header first><p>Title page</p></header><footer><p>Page <page-number/> of <page-count/></p></footer>"#,
        r#"<p>one</p><section/><header even><p>Even <a href="https://e.com/">link</a></p></header>"#,
        "<header><table><tr><td>left</td><td>right</td></tr></table></header><footer even><ul><li>note</li></ul></footer><p>two</p>",
        "<section/><section/><p>four</p>"
    );
    let m = round_trip(
        html,
        &[
            r#"<section data-section="1" data-first-page="true""#,
            r#"<header data-kind="first">"#,
            "Title page",
            "<footer>",
            r#"data-field="PAGE""#,
            r#"data-field="NUMPAGES""#,
            r#"<section data-section="2""#,
            r#"<header data-kind="even">"#,
            r#"href="https://e.com/""#,
            "<header>",
            "<td>",
            r#"<footer data-kind="even">"#,
            "<ul data-list=",
            r#"<section data-section="3""#,
            r#"<section data-section="4""#,
            "four</p>",
        ],
    );
    assert_eq!(m.matches("<section ").count(), 4, "{m}");
    round_trip(
        "<header><p>h</p></header><footer><p>f</p></footer>",
        &["<header>", "<footer>"],
    );
}

#[test]
fn notes() {
    for kind in ["footnote", "endnote"] {
        let html = format!(
            "<p>a<{kind}>n <b>one</b></{kind}> b</p><table><tr><td>c<{kind}>two</{kind}></td></tr></table>"
        );
        round_trip(
            &html,
            &["<b>one</b>", "two", &format!(r#"data-note-body="{kind}""#)],
        );
    }
}

/// read shows a picture without its bytes, so its markup is not sent back.
#[test]
fn images() {
    let src = png_url(40, 20);
    let html = format!(
        r#"<header><p><img src="{src}" alt="logo"></p></header><p>a <img src="{src}" width="80" height="30" alt="wide"> b <img src="{src}"> <img src="{src}" width="10"></p>"#
    );
    let out = created(&html);
    let m = markup_of(&out);
    for want in [
        r#"width="80" height="30" alt="wide""#,
        r#"width="40" height="20""#,
        r#"width="10" height="5""#,
        r#"alt="logo""#,
    ] {
        assert!(m.contains(want), "no {want} in\n{m}");
    }
    let names = opc::open_bytes(&out, opc::default_limits())
        .unwrap()
        .names();
    assert_eq!(
        names
            .iter()
            .filter(|n| n.starts_with("/word/media/"))
            .count(),
        1,
        "{names:?}"
    );
}

/// A list in an item of another is the next level of that list's numbering,
/// unless it has a data-list or that level cannot count as it says: then it
/// is a numbering of its own. Every item shows the number its html gives it.
#[test]
fn nested_lists() {
    for (html, want) in [
        // Each nested list starts again; two of one level share it.
        (
            "<ol><li>a<ol><li>b</li></ol></li><li>c<ol><li>d</li><li>e</li></ol></li></ol>",
            "1/1:1. 1/2:1. 1/1:2. 1/2:1. 1/2:2.",
        ),
        ("<ul><li>a<ol><li>b</li></ol></li></ul>", "1/1:• 1/2:1."),
        (
            r#"<ol><li>a<ol data-list="7"><li>b</li></ol></li></ol>"#,
            "1/1:1. 7/2:1.",
        ),
        (
            r#"<ol data-list="7"><li>a<ol><li>b</li></ol></li></ol>"#,
            "7/1:1. 7/2:1.",
        ),
        // Another format, or another start than the next number.
        (
            r#"<ol><li>a<ol><li>b</li></ol></li><li>c<ol type="a"><li>d</li></ol></li></ol>"#,
            "1/1:1. 1/2:1. 1/1:2. 2/2:a.",
        ),
        (
            r#"<ol><li>a<ol start="3"><li>b</li></ol></li><li>c<ol><li>d</li></ol></li></ol>"#,
            "1/1:1. 1/2:3. 1/1:2. 2/2:1.",
        ),
        (
            "<ol><li>a<ol><li>b</li></ol><ol><li>d</li></ol></li></ol>",
            "1/1:1. 1/2:1. 2/2:1.",
        ),
        // A level a list with a data-list is at stays that list's.
        (
            r#"<ol data-list="7"><li>a<ol><li>b</li></ol></li></ol><ol data-list="7" data-level="2" type="i"><li>c</li></ol>"#,
            "7/1:1. 1/2:1. 7/2:i.",
        ),
    ] {
        let page = round_trip(html, &[]);
        let attr = |tag: &str, name: &str| {
            let at = tag.find(&format!("{name}=\""))? + name.len() + 2;
            tag[at..].split('"').next().map(str::to_string)
        };
        let mut lists: Vec<String> = Vec::new();
        let mut got = Vec::new();
        for tag in page.split('<') {
            if tag.starts_with("ol ") || tag.starts_with("ul ") {
                let (id, level) = (attr(tag, "data-list"), attr(tag, "data-level"));
                lists.push(format!("{}/{}", id.unwrap(), level.unwrap()));
            } else if tag.starts_with("/ol") || tag.starts_with("/ul") {
                lists.pop();
            } else if tag.starts_with("li ") {
                let marker = attr(tag, "data-marker").unwrap();
                got.push(format!("{}:{marker}", lists.last().unwrap()));
            }
        }
        assert_eq!(got.join(" "), want, "{html}\n{page}");
    }
}
