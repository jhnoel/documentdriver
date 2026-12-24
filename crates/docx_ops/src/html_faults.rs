//! The faults of a plan's html values that the document has no part in,
//! found as the plan is decoded, so that every operation's come together.

use crate::*;
use cli::{Kind, Value};

/// Form is how an operation reads an html value.
#[derive(Clone, Copy)]
enum Form {
    /// A new paragraph (paragraph.insert).
    Paragraph,
    /// A paragraph's whole content (paragraph.replace).
    Replacement,
    /// Text in a paragraph (text.insert).
    Inline,
    /// A new cell's content.
    Cell,
    /// A header's or footer's paragraphs.
    Story,
}

/// html_values are the html values of operation op, named name, each with
/// its field.
fn html_values<'a>(name: &str, op: &'a Value) -> Vec<(String, &'a Value, Form)> {
    let (field, form) = match name {
        "paragraph.insert" => ("html", Form::Paragraph),
        "paragraph.replace" => ("html", Form::Replacement),
        "text.insert" => ("html", Form::Inline),
        "header.set" | "footer.set" => ("html", Form::Story),
        "table.insert" | "row.insert" | "column.insert" => ("cells", Form::Cell),
        _ => return Vec::new(),
    };
    let mut out = Vec::new();
    if let Some(v) = op.get(field) {
        strings(field.to_string(), v, form, &mut out);
    }
    out
}

/// strings adds the strings of v, at field: v itself, or those of a list or
/// a list of lists.
fn strings<'a>(field: String, v: &'a Value, form: Form, out: &mut Vec<(String, &'a Value, Form)>) {
    match v.kind {
        Kind::String => out.push((field, v, form)),
        // The decoded field is no deeper than table.insert's rows of cells.
        Kind::Array => {
            for (i, item) in v.items.iter().enumerate() {
                strings(cli::index(&field, i as i64), item, form, out);
            }
        }
        _ => {}
    }
}

/// refused is what form refuses of html s at field, or None.
fn refused(form: Form, s: &str, field: &str) -> Option<Rejection> {
    let err = match form {
        Form::Paragraph => (parse_insert_html(s).map_err(|err| parse_rejection(&err, field)))
            .and_then(|c| kept_note_reference(&c.atoms, field))
            .err(),
        // Marks read shows of the document's own comments and changes are
        // refused as content; what stands in their way is the paragraph,
        // which the operation names.
        Form::Replacement => parse_replacement_html(s)
            .err()
            .filter(|err| !err.is(&docx_build::err_content()))
            .map(|err| parse_rejection(&err, field)),
        Form::Inline => insert_pieces(s).err(),
        Form::Cell => cell_html(s, field).err(),
        // The tables of a story are the document's: it has a say.
        Form::Story if has_table(s) => None,
        Form::Story => story_paras(s).err(),
    };
    let first = rejection(&err?)?;
    (first.code == "invalid_operation").then_some(first)
}

/// fail_html records what is wrong with the html values of operation op,
/// named name, at path at, and reports whether nothing is: a value's syntax
/// error alone, with the place in the plan's text where it stands, or each
/// attribute and style property refused in it.
pub(crate) fn fail_html(d: &mut cli::Decoder, name: &str, op: &Value, at: &str) -> bool {
    let mut good = true;
    for (field, v, form) in html_values(name, op) {
        let Some(first) = refused(form, &v.str, &field) else {
            continue;
        };
        good = false;
        if let Some((_, offset)) = docx_html::syntax_error(&v.str) {
            let mut e = cli::Error::new(&first.code, &cli::join(at, &first.field), first.msg);
            e.span = Some(char_span(d.span(v), d.text(v), offset));
            d.add(e, None);
            continue;
        }
        let refusals = docx_html::fragment_refusals(&v.str);
        let mut all: Vec<Rejection> = refusals
            .iter()
            .filter_map(|err| rejection(&parse_rejection(err, &field)))
            .collect();
        if !all.iter().any(|r| first.msg.ends_with(&r.msg)) {
            all.push(first);
        }
        for r in all {
            d.fail(&r.code, &cli::join(at, &r.field), v, r.msg);
        }
    }
    good
}

/// char_span is the span of the character at byte offset of the string that
/// raw, a JSON string literal at span, stands for. A literal is on one line.
fn char_span(span: cli::Span, raw: &[u8], offset: usize) -> cli::Span {
    let raw = std::str::from_utf8(raw).unwrap_or_default();
    // The characters of raw passed, the opening quote first, and the bytes
    // of the string they stand for.
    let (mut passed, mut bytes) = (1, 0);
    let mut width = 1;
    let mut rest = raw.get(1..).unwrap_or_default();
    while let Some(c) = rest.chars().next() {
        let hex = |s: &str, from: usize| {
            let digits = s.get(from..from + 4)?;
            u32::from_str_radix(digits, 16).ok()
        };
        // An escape's length, and that of the character it stands for.
        let (len, stands) = match rest.as_bytes() {
            [b'\\', b'u', ..] => match hex(rest, 2) {
                Some(0xD800..=0xDBFF)
                    if rest.get(6..8) == Some("\\u")
                        && matches!(hex(rest, 8), Some(0xDC00..=0xDFFF)) =>
                {
                    (12, 4)
                }
                code => (6, code.and_then(char::from_u32).map_or(3, char::len_utf8)),
            },
            [b'\\', ..] => (2, 1),
            _ => (c.len_utf8(), c.len_utf8()),
        };
        let Some(next) = rest.get(len..) else { break };
        width = rest[..len].chars().count();
        if bytes + stands > offset {
            break;
        }
        (bytes, passed, rest) = (bytes + stands, passed + width, next);
    }
    let column = span.column + passed as i64;
    cli::Span {
        column,
        end_line: span.line,
        end_column: column + width as i64,
        ..span
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// faults are the errors of a direct plan of ops.
    fn faults(ops: &str) -> Vec<cli::Error> {
        let plan = format!(r#"{{"change_mode":"direct","ops":[{ops}]}}"#);
        parse_plan(plan.as_bytes()).1.0
    }

    #[test]
    fn every_operation_s_html_is_checked() {
        let got = faults(concat!(
            r#"{"op":"paragraph.insert","at":"0000000A","position":"after","html":["<p>a</p>","<p dir=x title=y>b</p>"]},"#,
            r#"{"op":"paragraph.replace","at":"0000000A","html":"<blink>x</blink>"},"#,
            r#"{"op":"table.insert","at":"0000000A","position":"after","rows":1,"columns":2,"cells":[["","<p style='foo:1'>c</p>"]]},"#,
            r#"{"op":"text.insert","at":"0000000A","position":"after","html":"<b>x</b>"},"#,
            r#"{"op":"header.set","at":"section:final","html":"<p class=a lang=b>x</p>"},"#,
            r#"{"op":"footer.set","at":"section:final","html":"<body class=a><p>x</p></body>"},"#,
            r#"{"op":"paragraph.delete","at":"x"}"#,
        ));
        let paths: Vec<&str> = got.iter().map(|e| &*e.path).collect();
        assert_eq!(
            paths,
            [
                "ops[0].html[1]@dir",
                "ops[0].html[1]@title",
                "ops[1].html<blink>",
                "ops[2].cells[0][1]@style",
                "ops[3].html",
                "ops[4].html@lang",
                "ops[5].html@class",
                "ops[6].at",
            ],
            "{got:?}"
        );
        assert!(got.iter().all(|e| e.span.is_some()));
    }

    /// The span of a syntax error is the character of the plan's text at
    /// which the parser stopped, whatever escapes are before it.
    #[test]
    fn a_syntax_error_has_its_place_in_the_plan() {
        for (html, stopped) in [
            ("a &foo; b", ";"),
            ("<p>a &foo; b</p>", ";"),
            (r#"<p class=\"x\">é\u00e9\ud83d\ude00\n&foo;</p>"#, ";"),
            (r"<p>&am\u0070</p>", r"\u0070"),
            ("<p>x<!-->", ">"),
        ] {
            let op = format!(r#"{{"op":"paragraph.replace","at":"0000000A","html":"{html}"}}"#);
            let plan = format!("{{\"change_mode\":\"direct\",\n\"ops\":[{op}]}}");
            let errs = parse_plan(plan.as_bytes()).1.0;
            assert_eq!(errs.len(), 1, "{html}: {errs:?}");
            let (e, span) = (&errs[0], errs[0].span.expect("a span"));
            assert!(e.message.starts_with("invalid HTML: "), "{e:?}");
            assert_eq!((span.line, span.end_line), (2, 2));
            let line = plan.lines().nth(1).expect("two lines");
            let at = line.chars().skip(span.column as usize - 1);
            let at: String = at.take((span.end_column - span.column) as usize).collect();
            assert_eq!(at, stopped, "{html}: {e:?}");
        }
    }
}
