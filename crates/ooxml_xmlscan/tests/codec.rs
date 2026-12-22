use ooxml_xmlscan::*;

#[test]
fn decode() {
    for (raw, text, attr) in [
        ("plain", "plain", "plain"),
        ("a&amp;b&lt;&gt;&quot;&apos;", "a&b<>\"'", "a&b<>\"'"),
        ("&#65;&#x42;&#x1F600;", "AB\u{1F600}", "AB\u{1F600}"),
        ("a\r\nb\rc\nd\te", "a\nb\nc\nd\te", "a b c d e"),
        (
            "&bogus; &#0; &#xD800; &",
            "&bogus; &#0; &#xD800; &",
            "&bogus; &#0; &#xD800; &",
        ),
        ("&#9;&#10;&#13;", "\t\n\r", "\t\n\r"),
        (
            "&#; &#x; &#X41; &#4294967361; &é;",
            "&#; &#x; &#X41; &#4294967361; &é;",
            "&#; &#x; &#X41; &#4294967361; &é;",
        ),
    ] {
        assert_eq!(
            (&*decode_text(raw), &*decode_attr(raw)),
            (text, attr),
            "{raw:?}"
        );
    }
    // A reference is read only when it ends within 64 bytes.
    let long = |zeros| format!("&#{}65;", "0".repeat(zeros));
    assert_eq!(
        (&*decode_text(&long(59)), &*decode_text(&long(60))),
        ("A", &*long(60))
    );
}

#[test]
fn escape() {
    for (s, text, double, single, minimal) in [
        ("plain", "plain", "plain", "plain", "plain"),
        (
            "a&b<c>d\"e'f",
            "a&amp;b&lt;c&gt;d\"e'f",
            "a&amp;b&lt;c&gt;d&quot;e'f",
            "a&amp;b&lt;c&gt;d\"e&apos;f",
            "a&amp;b&lt;c>d&quot;e'f",
        ),
        (
            "t\tn\nr\r",
            "t\tn\nr&#13;",
            "t&#9;n&#10;r&#13;",
            "t&#9;n&#10;r&#13;",
            "t&#9;n&#10;r&#13;",
        ),
        ("]]>", "]]&gt;", "]]&gt;", "]]&gt;", "]]>"),
        ("é&é", "é&amp;é", "é&amp;é", "é&amp;é", "é&amp;é"),
    ] {
        assert_eq!(
            [
                escape_text(s),
                escape_attr(s, b'"'),
                escape_attr(s, b'\''),
                escape_attr_minimal(s, b'"')
            ],
            [text, double, single, minimal]
        );
    }
}

/// Holds the codec to the tree: a raw attribute value or character data
/// that the tree accepts decodes as the tree decodes it, and any XML text
/// escapes to a raw value that the tree decodes back to it.
#[test]
fn codec_matches_tree() {
    fn parse(src: String) -> Option<ooxml_tree::Node> {
        ooxml_tree::parse_string(Box::leak(src.into_boxed_str()))
            .ok()?
            .root()
    }
    let v = |src| parse(src)?.attr("v").map(|v| v.to_string());
    for s in [
        "",
        "a&amp;b",
        "&#x1F600;",
        "a\r\nb",
        "\t\n\r",
        "\"'<>&",
        "]]>",
        "&#13;",
        "\0",
        "\" A=\"",
        "é\u{FFFE}",
    ] {
        if !s.contains('"')
            && let Some(want) = v(format!("<a v=\"{s}\"/>"))
        {
            assert_eq!(decode_attr(s), want, "{s:?}");
        }
        let plain = !s.contains(['<', '&']) && !s.contains("]]>");
        assert!(
            !plain || parse(format!("<a>{s}</a>")).is_some() == valid_chars(s),
            "{s:?}"
        );
        if !valid_chars(s) {
            continue;
        }
        for q in ['"', '\''] {
            let raw = escape_attr(s, q as u8);
            assert_eq!(v(format!("<a v={q}{raw}{q}/>")).as_deref(), Some(s));
            assert_eq!(
                (
                    &*decode_attr(&raw),
                    &*decode_attr(&escape_attr_minimal(s, q as u8))
                ),
                (s, s)
            );
        }
        let raw = escape_text(s);
        assert_eq!(decode_text(&raw), s);
        assert!(parse(format!("<a>{raw}</a>")).is_some(), "{raw:?}");
    }
}
