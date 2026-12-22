use crate::markup_test::self_closing;
use crate::*;
use std::collections::HashMap;

/// Pins `Node::start`, `off` and `end`: a nested element, a void
/// element, a valueless attribute, an element the parser implies, one
/// another tag closes, and input with CRLF (offsets into
/// normalize_newlines of it).
#[test]
fn spans() {
    type Span = (i64, i64, i64);
    type Case<'a> = (&'a str, Options, &'a [(&'a str, Span)]);
    /// Records the spans of the first element at each path of tags.
    fn walk(got: &mut HashMap<String, Span>, n: &Node, path: &str) {
        for k in n.kids.iter().filter(|k| !k.tag.is_empty()) {
            let p = if path.is_empty() {
                k.tag.to_string()
            } else {
                format!("{path}/{}", k.tag)
            };
            got.entry(p.clone()).or_insert((k.start, k.off, k.end));
            walk(got, k, &p);
        }
    }
    let cases: &[Case] = &[
        (
            r#"<ol><li><p id="a">x<b>y</b></p></li></ol>"#,
            Options::default(),
            &[
                ("ol", (0, 4, 41)),
                ("ol/li", (4, 8, 36)),
                ("ol/li/p", (8, 18, 31)),
                ("ol/li/p/b", (19, 22, 27)),
            ],
        ),
        (
            r#"<p>a<br>b<img src="x"></p>"#,
            Options::default(),
            &[
                ("p", (0, 3, 26)),
                ("p/br", (4, 8, 8)),
                ("p/img", (9, 22, 22)),
            ],
        ),
        (
            r#"<p><span data-c="0" hidden></span>z</p>"#,
            Options::default(),
            &[("p", (0, 3, 39)), ("p/span", (3, 27, 34))],
        ),
        (
            "<table><td>x</td></table>",
            Options::default(),
            &[
                ("table", (0, 7, 25)),
                ("table/tbody", (-1, 11, -1)),
                ("table/tbody/tr", (-1, 11, -1)),
                ("table/tbody/tr/td", (7, 11, 17)),
            ],
        ),
        ("<p>a<p>b", Options::default(), &[("p", (0, 3, -1))]),
        (
            "<p>a\r\nb</p>\r\n<p>c</p>",
            Options::default(),
            &[("p", (0, 3, 10))],
        ),
        (
            "<marker/>",
            self_closing(&["marker"]),
            &[("marker", (0, 9, 9))],
        ),
    ];
    for (input, opts, want) in cases {
        let root = parse_html(input, opts).unwrap();
        let mut got = HashMap::new();
        walk(&mut got, &root, "");
        for (p, w) in *want {
            assert_eq!(got.get(*p), Some(w), "{input:?}: {p}");
        }
        check_spans(&normalize_newlines(input), &root);
    }
}

/// Checks the span invariant of every element of the tree
/// parsed from `norm` (the input as normalize_newlines gives it): start is
/// -1 or the offset of a '<' before off; end is -1 or the offset just
/// after a '>', at or after off.
pub(crate) fn check_spans(norm: &str, n: &Node) {
    let (b, len) = (norm.as_bytes(), norm.len() as i64);
    for k in n.kids.iter().filter(|k| !k.tag.is_empty()) {
        if k.start != -1 {
            let ok = k.start >= 0 && k.start < k.off && k.off <= len && b[k.start as usize] == b'<';
            assert!(
                ok,
                "<{}> start {} off {} in {norm:?}",
                k.tag, k.start, k.off
            );
        }
        if k.end != -1 {
            let ok = k.end >= k.off && k.end <= len && k.end >= 1 && b[k.end as usize - 1] == b'>';
            assert!(ok, "<{}> end {} off {} in {norm:?}", k.tag, k.end, k.off);
        }
        check_spans(norm, k);
    }
}
