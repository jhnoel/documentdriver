use crate::*;

/// Inputs that must survive parse and serialise byte for byte, both
/// untouched and with every start tag rebuilt from its parts.
pub(crate) fn round_trip_cases() -> Vec<(&'static str, String)> {
    vec![
        ("minimal", r#"<a/>"#.to_string()),
        ("decl standalone", concat!(r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#, "\r\n", r#"<p:sld xmlns:p="urn:p"/>"#).to_string()),
        ("decl single quotes", r#"<?xml version='1.0' encoding='utf-8'?><r/>"#.to_string()),
        ("bom", "\u{feff}<?xml version=\"1.0\"?>\n<r/>".to_string()),
        ("bom no decl", "\u{feff}<r/>".to_string()),
        ("crlf everywhere", "<?xml version=\"1.0\"?>\r\n<r\r\n  a=\"1\"\r\n>\r\n  <c>x\r\ny</c>\r\n</r>\r\n".to_string()),
        ("lone cr", "<r>a\rb</r>".to_string()),
        ("prefixes", r#"<p:sld xmlns:a="urn:a" xmlns:p="urn:p" xmlns:r="urn:r"><p:cSld><a:off x="1" y="2"/><p:pic r:embed="rId2"/></p:cSld></p:sld>"#.to_string()),
        ("default ns redeclared", r#"<r xmlns="urn:1"><a xmlns="urn:2"><b xmlns=""><c/></b></a></r>"#.to_string()),
        ("prefix redeclared", r#"<x:r xmlns:x="urn:1"><x:a xmlns:x="urn:2"><x:b/></x:a></x:r>"#.to_string()),
        ("mixed quotes", r#"<r a='1' b="2" c='say "hi"' d="it's"/>"#.to_string()),
        ("entity refs", r#"<r a="&amp;&lt;&gt;&quot;&apos;">x &amp; y &lt; z &#x41;&#66;&#x1F600;</r>"#.to_string()),
        ("char ref whitespace in attr", r#"<r a="line&#10;break&#9;tab&#13;"/>"#.to_string()),
        ("literal whitespace in attr", "<r a=\"x\ny\tz\"/>".to_string()),
        ("comments and pis", "<?xml version=\"1.0\"?>\n<!-- before -->\n<?pi data?>\n<r><!--in--><?x y z?></r>\n<!-- after -->\n".to_string()),
        ("cdata", r#"<r><![CDATA[<not> & markup]]]></r>"#.to_string()),
        ("empty pair vs self-closing", r#"<r><a></a><b/><c /><d	/></r>"#.to_string()),
        ("unusual whitespace in tags", "<r\n\ta = \"1\"\n\tb\t=\t'2'\n   ><c\t\n/></r\n\t>".to_string()),
        ("end tag whitespace", r#"<r><a></a  ></r >"#.to_string()),
        ("doctype", r#"<!DOCTYPE r [ <!ELEMENT r ANY> <!-- ] > --> ]><r/>"#.to_string()),
        ("unicode names", r#"<ü:élan xmlns:ü="urn:u" ü:ñ="ß">日本語</ü:élan>"#.to_string()),
        ("trailing whitespace", "<r/>\n\n\t ".to_string()),
        ("mc alternate content", r#"<p:sp xmlns:p="urn:p" xmlns:mc="http://schemas.openxmlformats.org/markup-compatibility/2006" xmlns:a14="urn:a14" mc:Ignorable="a14"><mc:AlternateContent><mc:Choice Requires="a14"><a14:x/></mc:Choice><mc:Fallback><p:y/></mc:Fallback></mc:AlternateContent></p:sp>"#.to_string()),
        ("xml prefix", r#"<r xml:space="preserve" xml:lang="en"> x </r>"#.to_string()),
        ("gt in attr and text", r#"<r a="a>b">c>d</r>"#.to_string()),
        ("long attribute", format!(r#"<r v="{}"/>"#, "abc&amp;".repeat(200_000))),
        ("many attributes", format!("<r{}/>", many_attrs(500))),
        ("deep nesting", "<a>".repeat(MAX_DEPTH as usize) + &"</a>".repeat(MAX_DEPTH as usize)),
    ]
}

fn many_attrs(n: usize) -> String {
    (0..n)
        .map(|i| {
            format!(
                " a{}{}{i}=\"v\"",
                "x".repeat(i % 7),
                char::from(b'a' + (i % 26) as u8)
            )
        })
        .collect()
}

/// Marks every node as changed so that serialisation takes the re-emission
/// path everywhere instead of copying spans. A lossless tree must still
/// reproduce its input byte for byte.
pub(crate) fn rebuild_all(d: Document) {
    d.node().walk(&mut |n| {
        n.set(F_DIRTY, true);
        if n.kind() == Kind::ElementNode {
            n.set(F_TAG_DIRTY, true);
            n.own_attr_list(); // rebuild each attribute from its parts too
        }
        true
    });
}

#[test]
fn round_trip() {
    for (name, input) in round_trip_cases() {
        let doc = parse(input.as_bytes()).unwrap();
        assert!(
            doc.bytes() == input.as_bytes(),
            "{name}: untouched round trip differs"
        );
        rebuild_all(doc);
        assert!(
            doc.bytes() == input.as_bytes(),
            "{name}: rebuilt round trip differs"
        );
    }
}

#[test]
fn malformed() {
    let cases: &[(&str, &[u8])] = &[
        ("empty", br#""#),
        ("no root", br#"<?xml version="1.0"?>"#),
        ("two roots", br#"<a/><b/>"#),
        ("text outside root", br#"x<a/>"#),
        ("unclosed", br#"<a><b></a>"#),
        ("mismatched", br#"<a></b>"#),
        ("stray end", br#"<a/></a>"#),
        ("dup attr", br#"<a x="1" x="2"/>"#),
        (
            "dup expanded attr",
            br#"<a xmlns:p="u" xmlns:q="u" p:x="1" q:x="2"/>"#,
        ),
        ("unquoted", br#"<a x=1/>"#),
        ("no space between attrs", br#"<a x="1"y="2"/>"#),
        ("lt in attr", br#"<a x="<"/>"#),
        ("bad entity", br#"<a>&nbsp;</a>"#),
        ("bare amp", br#"<a>a & b</a>"#),
        ("bad char ref", br#"<a>&#0;</a>"#),
        ("bad hex ref", br#"<a>&#xZZ;</a>"#),
        ("undeclared prefix", br#"<p:a/>"#),
        ("undeclared attr prefix", br#"<a r:id="x"/>"#),
        ("decl not first", br#" <?xml version="1.0"?><a/>"#),
        (
            "decl bad encoding",
            br#"<?xml version="1.0" encoding="UTF-16"?><a/>"#,
        ),
        ("cdata end in text", br#"<a>]]></a>"#),
        ("double dash comment", br#"<a><!-- a -- b --></a>"#),
        ("control char", b"<a>\x01</a>"),
        ("invalid utf8", b"<a>\xff</a>"),
        ("bad name", br#"<1a/>"#),
        ("two colons", br#"<a:b:c xmlns:a="u"/>"#),
        ("xmlns prefix bound", br#"<a xmlns:xmlns="u"/>"#),
        ("empty prefix binding", br#"<a xmlns:p=""/>"#),
        ("cdata outside root", br#"<![CDATA[x]]><a/>"#),
        ("unterminated tag", br#"<a x="1""#),
        ("unterminated comment", br#"<a><!-- x</a>"#),
    ];
    for (name, input) in cases {
        assert!(parse(input).is_err(), "{name}: parsed");
        assert!(check(input).is_err(), "{name}: checked");
    }
}

/// The offset and line of an error: of the first bad character, valid UTF-8
/// or not.
#[test]
fn invalid_bytes() {
    let at = |b: &[u8]| parse(b).unwrap_err().to_string();
    assert_eq!(
        at(b"<a>\n\xff</a>"),
        "xml: line 2 (offset 4): invalid character or UTF-8 encoding"
    );
    assert_eq!(
        at(b"<a>\x01\n\xff</a>"),
        "xml: line 1 (offset 3): invalid character or UTF-8 encoding"
    );
    assert_eq!(
        at("<a>\u{ffff}</a>".as_bytes()),
        "xml: line 1 (offset 3): invalid character or UTF-8 encoding"
    );
}

#[test]
fn spans() {
    let input = r#"<r><a x="1">t</a><!--c--></r>"#;
    let root = parse_string(input).unwrap().root().unwrap();
    let (s, e) = root.elements()[0].span().unwrap();
    assert_eq!(&input[s as usize..e as usize], r#"<a x="1">t</a>"#);
    let c = root.children()[1];
    assert_eq!(c.kind(), Kind::CommentNode);
    assert_eq!(c.raw(), b"<!--c-->");
}

#[test]
fn decode() {
    let r = parse_string(
        "<r a=\"x&#10;y\nz\t&amp;\" b='&apos;'>p\r\nq &lt;&#x41;<![CDATA[&amp;]]></r>",
    )
    .unwrap()
    .root()
    .unwrap();
    assert_eq!(r.attr("a").unwrap(), "x\ny z &");
    assert_eq!(r.attr("b").unwrap(), "'");
    assert_eq!(r.text(), "p\nq <A&amp;");
}

#[test]
fn check_reports_the_line() {
    check(b"<a/>").unwrap();
    let err = check(b"<a>\n<b></a>").unwrap_err();
    assert_eq!(err.with_as::<SyntaxError, _>(|e| e.line), Some(2));
    assert!(err.to_string().contains("line 2"));
}

/// More attributes than are compared one by one.
#[test]
fn many_duplicate_attributes() {
    let tag = |extra: &str| {
        format!(
            "<r xmlns:p=\"u\" xmlns:q=\"u\"{}{extra}/>",
            many_attrs(100).replace(" a", " p:a")
        )
    };
    check(tag("").as_bytes()).unwrap();
    let err = |s: &str| check(tag(s).as_bytes()).unwrap_err().to_string();
    assert!(err(" p:aa0=\"\"").contains("duplicate attribute p:aa0"));
    assert_eq!(err(" q:aa0=\"\""), "xml: <r>: duplicate attribute {u}aa0");
}
