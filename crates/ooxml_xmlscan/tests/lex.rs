use ooxml_xmlscan::*;

/// Lexes all of src.
fn tokens(src: &str) -> Vec<Token> {
    let (mut out, mut i) = (Vec::new(), 0);
    while i < src.len() as i64 {
        let t = next(src, i).unwrap();
        assert!(t.start == i && t.end > i, "{t:?} at {i}: no progress");
        out.push(t);
        i = t.end;
    }
    out
}

fn text(src: &str, start: i64, end: i64) -> &str {
    &src[start as usize..end as usize]
}

fn is_syntax<T>(r: Result<T, gostd::Error>) -> bool {
    r.is_err_and(|e| e.is(&err_syntax()))
}

#[test]
fn next_kinds() {
    let src = "<?xml version=\"1.0\"?>\n<!DOCTYPE r [<!ENTITY a \"x>y\"><!-- ] > -->]>\
        <x:r a=\"1\" b='>/' >text&amp;<![CDATA[<c>]]><!-- <d/> --><?pi x?><e/><f\n g = \"h\"\t/></x:r >";
    let want = [
        (Kind::PI, "<?xml version=\"1.0\"?>", ""),
        (Kind::Text, "\n", ""),
        (
            Kind::Doctype,
            "<!DOCTYPE r [<!ENTITY a \"x>y\"><!-- ] > -->]>",
            "",
        ),
        (Kind::StartTag, "<x:r a=\"1\" b='>/' >", "x:r"),
        (Kind::Text, "text&amp;", ""),
        (Kind::CData, "<![CDATA[<c>]]>", ""),
        (Kind::Comment, "<!-- <d/> -->", ""),
        (Kind::PI, "<?pi x?>", ""),
        (Kind::EmptyTag, "<e/>", "e"),
        (Kind::EmptyTag, "<f\n g = \"h\"\t/>", "f"),
        (Kind::EndTag, "</x:r >", "x:r"),
    ];
    let got = tokens(src);
    let rows: Vec<_> = got
        .iter()
        .map(|t| (t.kind, text(src, t.start, t.end), t.name(src)))
        .collect();
    assert_eq!(rows, want);
    assert_eq!((got[3].local(src), got[1].local(src)), ("r", ""));
}

#[test]
fn next_syntax() {
    for src in [
        "<",
        "<a",
        "<a b>",
        "<a b=>",
        "<a b=1>",
        "<a b=\"1>",
        "<a b=\"1\"c=\"2\">",
        "<a b=\"<\">",
        "</>",
        "</a",
        "</a b>",
        "<!-- x",
        "<![CDATA[x",
        "<?x",
        "<!ELEMENT x>",
        "<!DOCTYPE x",
        "<a/ >",
        "<>",
        "< a>",
        "<a \"b\"=\"c\">",
        "<a =\"c\">",
    ] {
        assert!(is_syntax(next(src, 0)), "{src}");
    }
    for i in [i64::MIN, -1, 3, 100, i64::MAX] {
        assert!(is_syntax(next("<a>", i)), "{i}");
    }
}

#[test]
fn element_ends() {
    let src = "<a x=\"/a>\"><a><b/></a><!-- </a> --><![CDATA[</a>]]>t</a><z/>";
    let (content_end, end) = element_end(src, next(src, 0).unwrap()).unwrap();
    assert_eq!(
        (text(src, content_end, end), &src[end as usize..]),
        ("</a>", "<z/>")
    );
    let z = next(src, end).unwrap();
    assert_eq!(element_end(src, z).unwrap(), (z.end, z.end));
    for bad in ["<a><b></a>", "<a>", "<a><b>"] {
        assert!(is_syntax(element_end(bad, next(bad, 0).unwrap())), "{bad}");
    }
    assert!(is_syntax(element_end("x<a/>", next("x<a/>", 0).unwrap())));
}

#[test]
fn attributes() {
    let src = "<c r=\"A1\"  s = '2'\n\tt=\"a&amp;b&#10;c\" xmlns:x=\"u\"/>";
    let tok = next(src, 0).unwrap();
    let got: Vec<_> = attrs(src, tok)
        .map(|a| {
            (
                text(src, a.start, a.end()),
                a.name(src),
                a.raw(src),
                a.value(src).into_owned(),
            )
        })
        .collect();
    let want = [
        (" r=\"A1\"", "r", "A1", "A1"),
        ("  s = '2'", "s", "2", "2"),
        ("\n\tt=\"a&amp;b&#10;c\"", "t", "a&amp;b&#10;c", "a&b\nc"),
        (" xmlns:x=\"u\"", "xmlns:x", "u", "u"),
    ];
    assert_eq!(
        got,
        want.map(|(whole, name, raw, value)| (whole, name, raw, value.to_string()))
    );
    let a = find_attr(src, tok, "s").unwrap();
    assert_eq!((a.quote(src), a.raw(src)), (b'\'', "2"));
    assert_eq!(find_attr(src, tok, "x"), None);
    let end = next("</c>", 0).unwrap();
    assert_eq!(
        (attrs("</c>", end).count(), find_attr("</c>", end, "r")),
        (0, None)
    );
    // A token from another source never panics.
    assert_eq!(attrs("<c", tok).count(), 0);
}

#[test]
fn kinds_have_names() {
    assert_eq!(
        (
            Kind::Text.string(),
            Kind::PI.string(),
            Kind::Doctype.string()
        ),
        ("text", "processing instruction", "doctype")
    );
}
