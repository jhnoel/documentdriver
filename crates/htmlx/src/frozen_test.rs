use crate::html5_test::PARSE_HTML_SEEDS;
use crate::markup_test::{markup, markup_options};
use crate::texttokens_test::{docx_inputs, go_error, option_sets, random_input};
use crate::*;
use gostd::hash::Sha256;
use gostd::rand::Rand;
use gostd::{fmt, hex, strconv};
use std::fmt::Write;

/// The digest of frozen_results, the same as the Go parser's: every tree,
/// offset and error must be the same. Change it only with a parse change
/// that is meant, and say so in the commit.
const FROZEN_DIGEST: &str = "b61384cab078c455c2348d1da7aa43b3a28d5487fc1f584d6222593b95dfff5c";

/// Fragments that exercise the tag and attribute states:
/// names in either case, quoted, unquoted and empty values, character
/// references in values, duplicates, CR inside a tag and stray
/// characters in names and values.
const ATTR_PIECES: &[&str] = &[
    "<p",
    "<P",
    "<span",
    "<SPAN",
    "<a",
    "<td",
    "<table",
    "<section",
    "<image",
    "<br",
    "<h1",
    "<div",
    " id=x",
    r#" ID="1""#,
    " class='c d'",
    r#" style="color:red;font-size:12pt""#,
    r#" STYLE="TEXT-ALIGN:CENTER""#,
    r#" href="https://e.com/?a=1&amp;b=2""#,
    " title=a&amp;b",
    r#" title="&notin;&nbsp&#x41;&#65;&bogus;""#,
    " hidden",
    " data-ref=\"0001/opaque:1\"",
    " x",
    " x=",
    " =y",
    r#" "q""#,
    " a<b",
    " a=b`c",
    "\r\n",
    "\r",
    " id=x id=y",
    " ",
    "\t",
    "/",
    ">",
    "/>",
    "é",
    " é=日",
    "\0",
    "</p>",
    "</span>",
    "</a>",
    "</TD>",
    "</table>",
    "text",
    " more text ",
    "&amp;",
    "&",
    "<!-- c -->",
];

/// Calls `f` with the parse results the digest covers, one line
/// each: the input, the options and full_dump of the tree, or the error.
/// The inputs are the fuzz seeds, the docx golden inputs, seeded random
/// joins of TEXT_PIECES and of ATTR_PIECES, character references in text
/// and attribute values longer than any name, and markup.
fn frozen_results(mut f: impl FnMut(&str)) {
    let mut inputs: Vec<String> = PARSE_HTML_SEEDS.iter().map(|s| s.to_string()).collect();
    inputs.extend(docx_inputs());
    let mut r = Rand::new_pcg(3, 4);
    for _ in 0..3000 {
        let n = 1 + r.int_n(24);
        inputs.push(random_input(&mut r, n));
    }
    for _ in 0..3000 {
        let n = 1 + r.int_n(30);
        inputs.push(
            (0..n)
                .map(|_| ATTR_PIECES[r.int_n(ATTR_PIECES.len() as i64) as usize])
                .collect(),
        );
    }
    let long = "x".repeat(40);
    for reference in [
        "&CounterClockwiseContourIntegral;".to_string(),
        "&CounterClockwiseContourIntegralx;".to_string(),
        format!("&amp{long};"),
        format!("&amp{long}"),
        format!("&{long};"),
        format!("&{long}"),
    ] {
        inputs.push(format!("<p>{reference}y"));
        inputs.push(format!("<p title=\"{reference}\">y"));
        inputs.push(format!("<p title={reference}>y"));
    }
    inputs.push(markup(120));
    let mut sets = option_sets().to_vec();
    sets.push(markup_options());
    for input in &inputs {
        for (i, opts) in sets.iter().enumerate() {
            let res = match parse_html(input, opts) {
                Ok(root) => full_dump(&root),
                Err(e) => go_error(&e),
            };
            f(&format!("{} {i}\n{res}", strconv::quote(input)));
        }
    }
}

/// Renders a tree with everything parse_html sets on a node:
/// tag, offset, attributes in order, and text, one node per line.
fn full_dump(n: &Node) -> String {
    fn walk(b: &mut String, n: &Node, d: usize) {
        b.push_str(&" ".repeat(d));
        if n.tag.is_empty() {
            writeln!(b, "{} {}", n.off, fmt::q(&n.text)).unwrap();
            return;
        }
        write!(b, "<{}> {}", n.tag, n.off).unwrap();
        for a in &n.attrs {
            write!(b, " {}={}", fmt::q(&a.name), fmt::q(&a.value)).unwrap();
        }
        if !n.text.is_empty() {
            write!(b, " text={}", fmt::q(&n.text)).unwrap();
        }
        b.push('\n');
        for k in &n.kids {
            walk(b, k, d + 1);
        }
    }
    let mut b = String::new();
    walk(&mut b, n, 0);
    b
}

/// Holds the parser to the results of the Go parser, kept as a digest: the
/// same trees, offsets, attributes and errors on every input of
/// frozen_results.
#[test]
fn frozen_digest() {
    let mut h = Sha256::new();
    frozen_results(|line| {
        h.write(line.as_bytes());
        h.write(&[0]);
    });
    assert_eq!(
        hex::encode_to_string(&h.sum()),
        FROZEN_DIGEST,
        "a parse result changed"
    );
}
