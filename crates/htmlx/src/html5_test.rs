use crate::markup_test::self_closing;
use crate::span_test::check_spans;
use crate::texttokens_test::differential;
use crate::*;

pub(crate) fn parse_dump(input: &str, opts: &Options) -> String {
    match parse_html(input, opts) {
        Ok(root) => dump(&root),
        Err(e) => panic!("parse_html({input:?}): {e}"),
    }
}

#[test]
fn optional_end_tags() {
    for (input, want) in [
        ("<p>a<p>b", "<p>\n  \"a\"\n<p>\n  \"b\"\n"),
        (
            "<ul><li>a<li>b</ul>",
            "<ul>\n  <li>\n    \"a\"\n  <li>\n    \"b\"\n",
        ),
        (
            "<table><td>a<td>b</table>",
            "<table>\n  <tbody>\n    <tr>\n      <td>\n        \"a\"\n      <td>\n        \"b\"\n",
        ),
        ("<h1>a<h2>b", "<h1>\n  \"a\"\n<h2>\n  \"b\"\n"),
        ("<p>a</p></p>", "<p>\n  \"a\"\n<p>\n"),
        ("<p>a</br>", "<p>\n  \"a\"\n  <br>\n"),
        ("<p><image src=x></image>", "<p>\n  <img>\n    src=\"x\"\n"),
        ("<p><span>a</p>b", "<p>\n  <span>\n    \"a\"\n\"b\"\n"),
        (
            "<p>a &amp; &nbsp;&notin; AT&T",
            "<p>\n  \"a & \u{a0}∉ AT&T\"\n",
        ),
    ] {
        assert_eq!(parse_dump(input, &Options::default()), want, "{input:?}");
    }
}

/// `Options::skip_text` leaves out the text nodes, and only those.
#[test]
fn skip_text() {
    fn without_text(n: &Node) -> Node {
        let kids = n
            .kids
            .iter()
            .filter(|k| !k.tag.is_empty())
            .map(|k| std::rc::Rc::new(without_text(k)))
            .collect();
        Node { kids, ..n.clone() }
    }
    for input in [
        "",
        "a",
        "<p>a<b>b</b>c<p>d",
        "<ul>x<li>a<li><p>b</ul>c",
        "<table> <tr> <td>a</table>b",
        "<p>a</p>b</p><i>c<p>d</i>e",
        "<table>x<tr></table>",
        "<table><tr>x</table>",
    ] {
        for strict in [false, true] {
            let parse = |skip_text| {
                parse_html(
                    input,
                    &Options {
                        strict,
                        skip_text,
                        ..Options::default()
                    },
                )
                .map_err(|e| e.to_string())
            };
            assert_eq!(
                parse(true).map(|n| (*n).clone()),
                parse(false).map(|n| without_text(&n)),
                "{input}"
            );
        }
    }
}

/// With `Options::aside`, <aside> is a block container, as <div>
/// is: it closes the open <p>, and its end tag closes it. Without it,
/// <aside> is unsupported.
#[test]
fn aside() {
    let input = "<p>a<aside><div>b</div></aside>c";
    let opts = Options {
        aside: true,
        ..Options::default()
    };
    assert_eq!(
        parse_dump(input, &opts),
        "<p>\n  \"a\"\n<aside>\n  <div>\n    \"b\"\n\"c\"\n"
    );
    let err = parse_html(input, &Options::default()).unwrap_err();
    assert_eq!(err.to_string(), "unsupported HTML element <aside>");
}

#[test]
fn document() {
    let input = "<!DOCTYPE html><html><head><title>t</title><style>li > p {}</style></head>\n<body><p>x</p></body></html>\n";
    let want = "<head>\n  <title>\n    \"t\"\n  <style>\n    \"li > p {}\"\n\"\\n\"\n<body>\n  <p>\n    \"x\"\n  \"\\n\"\n";
    assert_eq!(
        parse_dump(
            input,
            &Options {
                document: true,
                ..Options::default()
            }
        ),
        want
    );
}

#[test]
fn self_closing_elements() {
    let got = parse_dump("<p><marker/>a<span/>b</p>", &self_closing(&["marker"]));
    assert_eq!(got, "<p>\n  <marker>\n  \"a\"\n  <span>\n    \"b\"\n");
}

#[test]
fn rejected() {
    let deep = "<b>".repeat(200);
    for (input, want) in [
        (
            "<p>a<b>b<p>c",
            "unsupported HTML structure: <p> closes the open <p> while <b> is still open",
        ),
        (
            "<table>x</table>",
            "unsupported HTML structure: text directly inside <table> (docxdriver moves it before the table)",
        ),
        (
            "<table><p>x</p></table>",
            "unsupported HTML structure: <p> directly inside <table> (docxdriver moves it before the table)",
        ),
        (
            "<p><b><i>x</b></i></p>",
            "unsupported HTML structure: </b> does not close the innermost open element <i>",
        ),
        (
            "<a href=1>x<a href=2>y",
            "unsupported HTML structure: <a> inside an open <a>",
        ),
        (
            "<p><math><mi>x</mi></math>",
            "unsupported HTML element <math>",
        ),
        ("<select></select>", "unsupported HTML element <select>"),
        (
            "<p a=\"1\" a=\"2\">x</p>",
            "duplicate HTML attribute a; write it once",
        ),
        (
            "<p>x<!-->",
            "ParseDiagnostic { severity: Error, message: \"abrupt-closing-of-empty-comment\", location: SourceLocation { line: 1, column: 10, byte_offset: 9 } }",
        ),
        (
            "<p>\r\n&bogus;",
            "ParseDiagnostic { severity: Error, message: \"unknown-named-character-reference\", location: SourceLocation { line: 2, column: 8, byte_offset: 12 } }",
        ),
        (&deep, "HTML nesting exceeds 128 elements"),
    ] {
        let err = parse_html(input, &Options::default()).unwrap_err();
        assert_eq!(err.to_string(), want, "{input:?}");
    }
    let err = parse_html_bytes(b"<p>x\xff</p>", &Options::default()).unwrap_err();
    assert_eq!(err.to_string(), "HTML input is not valid UTF-8");
    let err = parse_html("<select>", &Options::default()).unwrap_err();
    assert!(err.downcast_ref::<UnsupportedError>().is_some());
}

/// The seed inputs of the parser's fuzz target.
pub(crate) const PARSE_HTML_SEEDS: &[&str] = &[
    "<p>a<b>b</b></p>",
    "<table><tr><td>x</table>",
    "<ul><li>a<li>b</ul>",
    "<!DOCTYPE html><html><head><style>x</style></head><body><p>x</p></body></html>",
    "<p>&amp;&nbsp;&#x41;</p><!-- c -->",
    "<p title='a&b'>x</p>",
    "<p>Claim<footnote>Source, <i>2024</i>.</footnote> continues.</p>",
    "<p>a<footnote>b<footnote>c</p></footnote>",
    r#"<p>a<sup data-note="footnote" data-note-id="1"><a>1</a></sup></p><aside data-notes="footnote"><div data-note-body="footnote" data-note-id="1"><p>n</p></div></aside>"#,
    "<p>a<aside><b>x<aside></p>",
    r#"<ol data-list="1"><li data-marker="1."><p id="A">x<span data-c="0" hidden></span>y<br>z</p></li></ol>"#,
    "<P>a\r\n<B>b</b>\r</P><td>c</td><image src=x></image></p></br>",
];

/// Holds the seeds, whole and cut at every character, to the properties of
/// the fuzz target: the parse never panics or builds a tree deeper than
/// MAX_DEPTH, every element's span holds (check_spans), and it gives the same
/// tokens and tree or error as the per-character tokenizer oracle (differential).
#[test]
fn seeds() {
    for seed in PARSE_HTML_SEEDS {
        for (i, _) in seed.char_indices().chain([(seed.len(), ' ')]) {
            for input in [&seed[..i], &seed[i..]] {
                differential(input);
                for document in [false, true] {
                    // Document input is parsed as create parses it, <aside> included.
                    let opts = Options {
                        document,
                        aside: document,
                        ..self_closing(&["section"])
                    };
                    let Ok(root) = parse_html(input, &opts) else {
                        continue;
                    };
                    assert!(depth_of(&root) <= MAX_DEPTH + 1, "{input:?}");
                    check_spans(&normalize_newlines(input), &root);
                }
            }
        }
    }
}

fn depth_of(n: &Node) -> i64 {
    n.kids.iter().map(|k| depth_of(k)).max().unwrap_or(0) + 1
}

/// `Node::attr` gives the first value of a name, and `text_content` the text
/// in document order.
#[test]
fn node_accessors() {
    let root = parse_html("<p id=x hidden>a<b>b</b>c</p>d", &Options::default()).unwrap();
    let p = &root.kids[0];
    assert_eq!(
        (p.attr("id"), p.attr("hidden"), p.attr("class")),
        (Some("x"), Some(""), None)
    );
    assert_eq!(root.text_content(), "abcd");
}

/// A page tag no element comes of holds nothing, so strict input refuses
/// its attributes; one that has none is read past.
#[test]
fn attributes_of_tags_that_are_no_element() {
    let strict = |input: &str, document: bool| {
        let opts = Options {
            strict: true,
            document,
            ..Default::default()
        };
        parse_html(input, &opts).map_err(|err| err.to_string())
    };
    for (input, document, want) in [
        (
            "<body class=a><p>x</p></body>",
            false,
            "unknown HTML attribute class on <body>",
        ),
        (
            "<p>x</p><head id=a>",
            false,
            "unknown HTML attribute id on <head>",
        ),
        (
            "<html><body><p>x</p><head id=a></body></html>",
            true,
            "unknown HTML attribute id on <head>",
        ),
    ] {
        assert_eq!(strict(input, document).unwrap_err(), want, "{input}");
    }
    assert!(strict("<body><p>x</p></body>", false).is_ok());
    assert!(strict("<html><body class=a><p>x</p></body></html>", true).is_ok());
}
