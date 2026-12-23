use crate::html5_test::PARSE_HTML_SEEDS;
use crate::markup_test::self_closing;
use crate::*;
use gostd::rand::Rand;

// The oracle below is the tokenizer's data state as it was before text
// runs became one token: it queues one character token per character of a run.
// oracle_parse drives the unchanged builder with it, so every difference a
// test finds is the text-token change. It lives only in this file.

/// The per-character data state: state_data without text tokens.
fn oracle_state_data(t: &mut Tokenizer<'_>) {
    let rest = &t.input[t.pos..];
    let run = &rest[..rest.find(['<', '&', '\0']).unwrap_or(rest.len())];
    if run.is_empty() {
        return t.step();
    }
    for r in run.chars() {
        t.emit_char(r);
    }
    t.pos += run.len();
}

/// next_token with oracle_state_data in place of the data state.
fn oracle_next<'a>(t: &mut Tokenizer<'a>) -> Token<'a> {
    loop {
        if t.err.is_some() {
            return Token::default();
        }
        if let Some(tok) = t.pending.pop_front() {
            return tok;
        }
        if t.state == State::Data {
            oracle_state_data(t)
        } else {
            t.step()
        }
    }
}

/// parse_html where every character reaches the builder as its own token.
fn oracle_parse(input: &str, opts: &Options) -> gostd::Result<std::rc::Rc<Node>> {
    let normalized = normalize_newlines(input);
    let mut b = new_builder(&normalized, opts);
    b.run_over(oracle_next);
    b.result(input)
}

/// One token of a tokenizer stream with the tokenizer's
/// position after it was returned; runs of character and text tokens are
/// one item holding their characters.
#[derive(Debug, PartialEq)]
enum Item<'a> {
    Text(String, usize),
    Other(Token<'a>, usize),
}

/// Tokenizes `norm` without a builder (every tag leaves the
/// tokenizer in the data state) through `next`, and coalesces character and
/// text tokens; the last item records the tokenizer's error, if any.
fn token_stream<'a>(
    norm: &'a str,
    next: impl Fn(&mut Tokenizer<'a>) -> Token<'a>,
) -> (Vec<Item<'a>>, Option<TokError>) {
    let mut t = new_tokenizer(norm);
    let mut out = Vec::new();
    for _ in 0..4 * norm.len() + 8 {
        let tok = next(&mut t);
        if matches!(tok.kind, TokenKind::Char | TokenKind::Text) {
            if !matches!(out.last(), Some(Item::Text(..))) {
                out.push(Item::Text(String::new(), 0));
            }
            if let Some(Item::Text(s, pos)) = out.last_mut() {
                if tok.kind == TokenKind::Char {
                    s.push(tok.r)
                } else {
                    s.push_str(tok.data)
                }
                *pos = t.pos;
            }
            continue;
        }
        let end = tok.kind == TokenKind::Eof;
        out.push(Item::Other(tok, t.pos));
        if end {
            break;
        }
    }
    (out, t.err)
}

/// The option sets callers pass.
pub(crate) fn option_sets() -> [Options; 4] {
    [
        Options::default(),
        Options {
            strict: true,
            ..Options::default()
        },
        Options {
            document: true,
            aside: true,
            ..self_closing(&["section"])
        },
        Options {
            document: true,
            strict: true,
            ..Options::default()
        },
    ]
}

/// Fails when `input` tokenizes or parses differently through
/// the text-token path and the per-character oracle, in each option set a
/// caller passes.
pub(crate) fn differential(input: &str) {
    let norm = normalize_newlines(input);
    let got = token_stream(&norm, Tokenizer::next_token);
    assert_eq!(got, token_stream(&norm, oracle_next), "tokens of {input:?}");
    for opts in option_sets() {
        let (got, want) = (parse_html(input, &opts), oracle_parse(input, &opts));
        match (&got, &want) {
            (Ok(got), Ok(want)) => assert_eq!(got, want, "{input:?} {opts:?}"),
            (Err(got), Err(want)) => {
                assert_eq!(go_error(got), go_error(want), "{input:?} {opts:?}")
            }
            _ => panic!("{input:?} {opts:?}: {got:?}, want {want:?}"),
        }
    }
}

/// Renders a parse error with every field, as Go's %#v does.
pub(crate) fn go_error(e: &gostd::Error) -> String {
    if let Some(e) = e.downcast_ref::<SyntaxError>() {
        let code = gostd::fmt::q(&e.code);
        return format!(
            "&htmlx.SyntaxError{{Code:{code}, Line:{}, Column:{}, Offset:{}}}",
            e.line, e.column, e.offset
        );
    }
    let e = e
        .downcast_ref::<UnsupportedError>()
        .expect("a parse error is one of two types");
    format!(
        "&htmlx.UnsupportedError{{Msg:{}, Off:{}}}",
        gostd::fmt::q(&e.msg),
        e.off
    )
}

/// The fragments random_input joins: text of each kind the
/// data state treats apart (ASCII, multibyte, whitespace, NUL, CR and
/// CRLF, character references, stray < and &), and the tags whose
/// insertion modes treat whitespace and other characters differently
/// (document modes before and after body, table sections, raw text).
const TEXT_PIECES: &[&str] = &[
    "x",
    "word ",
    "é",
    "日本",
    "\u{1F600}",
    " ",
    "\t",
    "\n",
    "\x0c",
    "\r",
    "\r\n",
    "\0",
    "&amp;",
    "&",
    "&#0;",
    "&#x41;",
    "&notin",
    "&nbsp;",
    "&bogus;",
    "&#",
    "<",
    "</",
    "< x",
    "<3",
    "a<b",
    "<!-- c -->",
    "<!---->",
    "<!DOCTYPE html>",
    "<html>",
    "</html>",
    "<head>",
    "</head>",
    "<body>",
    "</body>",
    "<p>",
    "</p>",
    "<b>",
    "</b>",
    "<i>",
    "</i>",
    "<br>",
    "<br/>",
    "<span>",
    "</span>",
    "<div>",
    "</div>",
    "<table>",
    "</table>",
    "<tr>",
    "<td>",
    "</td>",
    "<tbody>",
    "<ul>",
    "<li>",
    "<title>",
    "</title>",
    "<style>",
    "</style>",
    "<textarea>",
    "</textarea>",
    "<pre>",
    "</pre>",
    "<p title='a&amp;b'>",
    r#"<a href="x">"#,
    "</a>",
    "<section/>",
    "<aside>",
    "</aside>",
];

/// Joins `n` pieces of TEXT_PIECES chosen by `r`.
pub(crate) fn random_input(r: &mut Rand, n: i64) -> String {
    (0..n)
        .map(|_| TEXT_PIECES[r.int_n(TEXT_PIECES.len() as i64) as usize])
        .collect()
}

/// The HTML strings up to 300 bytes in the sources, tests, skills and docs
/// of docxdriver 0.5.2 (MIT: testdata/docx/LICENSE-docxdriver), with
/// hand-written cases and one mutated input per tokenizer error code.
pub(crate) fn docx_inputs() -> Vec<String> {
    let data = include_bytes!("../testdata/docx-inputs.json");
    let inputs = gostd::json::parse(data).unwrap();
    inputs
        .as_array()
        .unwrap()
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

/// Holds the text-token tokenizer to the
/// per-character oracle: the same token stream once characters are
/// coalesced, the same position after each token, the same error, and the
/// same tree or error from parse_html in each option set, on the fuzz
/// seeds, the rejection table, the docx inputs, every single piece
/// and pair of TEXT_PIECES, and seeded random inputs.
#[test]
fn text_tokens_match_characters() {
    let mut inputs: Vec<String> = PARSE_HTML_SEEDS.iter().map(|s| s.to_string()).collect();
    inputs.extend(docx_inputs());
    let table = [
        "<p>a<b>b<p>c",
        "<table>x</table>",
        "<p>x<!-->",
        "<p>\r\n&bogus;",
        "<p a=\"1\" a=\"2\">x</p>",
        "",
    ];
    inputs.extend(table.map(String::from));
    inputs.push("<b>".repeat(200) + "x");
    inputs.push("x".repeat(5000));
    inputs.push("<p>".to_string() + &"a b\r\n".repeat(1000));
    inputs.push("<table>  \n<tr><td>x</td></tr>\t</table>".into());
    for a in TEXT_PIECES {
        inputs.push(a.to_string());
        for b in TEXT_PIECES {
            inputs.extend([
                format!("{a}{b}"),
                format!("<p>{a}{b}"),
                format!("<!DOCTYPE html>{a}{b}x"),
            ]);
        }
    }
    let mut r = Rand::new_pcg(1, 2);
    for _ in 0..3000 {
        let n = 1 + r.int_n(24);
        inputs.push(random_input(&mut r, n));
    }
    for input in &inputs {
        differential(input);
    }
}

/// Checks that a run of data characters reaches the
/// builder as one token, whatever its length.
#[test]
fn long_text_one_token() {
    let input = format!("<p>{}</p>", "x".repeat(100_000));
    let mut tok = new_tokenizer(&input);
    tok.next_token(); // <p>
    let got = tok.next_token();
    assert_eq!((got.kind, got.data.len()), (TokenKind::Text, 100_000));
    assert!(tok.pending.is_empty());
}
