use crate::*;
use gostd::Result;
use std::collections::BTreeMap;

const NS_A: &str = "http://schemas.openxmlformats.org/drawingml/2006/main";
const NS_P: &str = "http://schemas.openxmlformats.org/presentationml/2006/main";
const NS_R: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

pub(crate) fn slide() -> String {
    format!(
        concat!(
            r#"<?xml version="1.0" encoding="UTF-8" standalone="yes"?>"#,
            "\r\n",
            r#"<p:sld xmlns:a="{}" xmlns:r="{}" xmlns:p="{}">"#,
            r#"<p:cSld><p:spTree>"#,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="2" name='Box &amp; co'/></p:nvSpPr>"#,
            r#"<p:spPr><a:xfrm rot="0"><a:off x="100"  y='200'/><a:ext cx="10" cy="20"></a:ext></a:xfrm></p:spPr></p:sp>"#,
            r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="Other"/></p:nvSpPr><p:spPr/></p:sp>"#,
            r#"</p:spTree></p:cSld></p:sld>"#
        ),
        NS_A, NS_R, NS_P
    )
}

pub(crate) fn must_parse(s: &str) -> Document {
    parse(s.as_bytes()).unwrap()
}

pub(crate) fn must_select1(d: Document, sel: &str) -> Node {
    let ns = d.select(sel).unwrap();
    assert_eq!(ns.len(), 1, "select({sel})");
    ns[0]
}

fn ns(pairs: &[(&str, &str)]) -> BTreeMap<String, String> {
    pairs
        .iter()
        .map(|(p, u)| (p.to_string(), u.to_string()))
        .collect()
}

/// Applies f to a fresh parse of input and checks the serialisation against
/// want, and that it is well formed.
fn edit(input: &str, f: impl FnOnce(Document) -> Result<()>, want: &str) {
    let d = must_parse(input);
    f(d).unwrap();
    let got = String::from_utf8(d.bytes()).unwrap();
    assert_eq!(got, want);
    check(got.as_bytes()).unwrap();
}

fn replaced(from: &str, to: &str) -> String {
    let s = slide();
    assert!(s.contains(from), "{from}");
    s.replacen(from, to, 1)
}

#[test]
fn set_attr_changes_only_its_bytes() {
    let cases = [
        ("//a:ext", "cx", "999", r#"cx="10""#, r#"cx="999""#),
        ("//a:off", "y", "it's", "y='200'", "y='it&apos;s'"),
        ("//a:off", "x", "5", r#"x="100"  y"#, r#"x="5"  y"#),
        (
            "//p:cNvPr[@id='3']",
            "name",
            r#"a<b&"c""#,
            r#"name="Other""#,
            r#"name="a&lt;b&amp;&quot;c&quot;""#,
        ),
        (
            "//a:xfrm",
            "flipH",
            "1",
            r#"<a:xfrm rot="0">"#,
            r#"<a:xfrm rot="0" flipH="1">"#,
        ),
    ];
    for (sel, attr, val, from, to) in cases {
        edit(
            &slide(),
            |d| must_select1(d, sel).set_attr(attr, val),
            &replaced(from, to),
        );
    }
}

#[test]
fn set_attr_same_value_is_no_op() {
    let d = must_parse(&slide());
    must_select1(d, "//p:cNvPr[@id='2']")
        .set_attr("name", "Box & co")
        .unwrap();
    assert!(!d.modified());
}

#[test]
fn remove_attr() {
    edit(
        &slide(),
        |d| {
            assert!(must_select1(d, "//a:off").remove_attr("x"));
            Ok(())
        },
        &replaced(r#"<a:off x="100"  y='200'/>"#, "<a:off  y='200'/>"),
    );
}

#[test]
fn set_attr_undeclared_prefix() {
    let err = must_select1(must_parse(&slide()), "//a:off")
        .set_attr("zz:q", "1")
        .unwrap_err();
    assert!(err.is(&err_undeclared_prefix()));
    assert_eq!(
        err.to_string(),
        r#"tree: attribute zz:q on <a:off>: undeclared namespace prefix "zz""#
    );
}

#[test]
fn set_attr_ns() {
    // r is declared on the root: reuse it.
    edit(
        &slide(),
        |d| must_select1(d, "//p:cNvPr[@id='3']").set_attr_ns(NS_R, "rel", "id", "rId4"),
        &replaced(r#"name="Other"/>"#, r#"name="Other" r:id="rId4"/>"#),
    );
    // An unknown namespace is declared on the element itself.
    edit(
        &slide(),
        |d| must_select1(d, "//p:cNvPr[@id='3']").set_attr_ns("urn:x", "x", "y", "1"),
        &replaced(
            r#"name="Other"/>"#,
            r#"name="Other" xmlns:x="urn:x" x:y="1"/>"#,
        ),
    );
}

#[test]
fn insert_new_element_reuses_prefix() {
    // The caller suggests prefix "dm", but "a" is in scope for the URI.
    edit(
        &slide(),
        |d| must_select1(d, "//p:sp[2]/p:spPr").append_child(new_element(NS_A, "dm", "solidFill")?),
        &replaced(
            "<p:spPr/></p:sp></p:spTree>",
            "<p:spPr><a:solidFill/></p:spPr></p:sp></p:spTree>",
        ),
    );
}

#[test]
fn insert_new_element_declares_missing_namespace_locally() {
    edit(
        &slide(),
        |d| must_select1(d, "//p:sp[2]/p:spPr").append_child(new_element("urn:ext", "e", "thing")?),
        &replaced(
            "<p:spPr/></p:sp></p:spTree>",
            r#"<p:spPr><e:thing xmlns:e="urn:ext"/></p:spPr></p:sp></p:spTree>"#,
        ),
    );
}

#[test]
fn insert_fragment() {
    let cases = [
        // prefix in scope
        (
            r#"<a:ln w="12700"><a:noFill/></a:ln>"#,
            ns(&[]),
            r#"<p:spPr><a:ln w="12700"><a:noFill/></a:ln></p:spPr>"#,
        ),
        // hinted prefix renamed to in-scope prefix
        (
            r#"<d:ln d:x="1"><d:noFill/></d:ln>"#,
            ns(&[("d", NS_A)]),
            r#"<p:spPr><a:ln a:x="1"><a:noFill/></a:ln></p:spPr>"#,
        ),
        // hinted prefix not in scope declared on new element
        (
            "<q:a><q:b/></q:a>",
            ns(&[("q", "urn:q")]),
            r#"<p:spPr><q:a xmlns:q="urn:q"><q:b/></q:a></p:spPr>"#,
        ),
        // fragment declares its own namespace
        (
            r#"<z:a xmlns:z="urn:z"/>"#,
            ns(&[]),
            r#"<p:spPr><z:a xmlns:z="urn:z"/></p:spPr>"#,
        ),
        // text and comment
        (
            "x<!--c--><a:b/>",
            ns(&[]),
            "<p:spPr>x<!--c--><a:b/></p:spPr>",
        ),
    ];
    for (frag, ns, want) in cases {
        edit(
            &slide(),
            |d| {
                must_select1(d, "//p:sp[2]/p:spPr")
                    .insert_fragment(0, frag.as_bytes(), &ns)
                    .map(|_| ())
            },
            &replaced(
                "<p:spPr/></p:sp></p:spTree>",
                &format!("{want}</p:sp></p:spTree>"),
            ),
        );
    }
}

#[test]
fn insert_fragment_errors() {
    // malformed, undeclared prefix, undeclared attribute prefix
    for frag in ["<a:ln><a:noFill></a:ln>", "<zz:a/>", r#"<a:b zz:c="1"/>"#] {
        let d = must_parse(&slide());
        let res = must_select1(d, "//p:sp[2]/p:spPr").insert_fragment(0, frag.as_bytes(), &ns(&[]));
        assert!(res.is_err(), "{frag}");
        assert!(!d.modified(), "{frag}: failed insert modified the document");
    }
}

#[test]
fn default_namespace_fragment() {
    let ct = r#"<?xml version="1.0"?><Types xmlns="urn:ct"><Default Extension="xml" ContentType="application/xml"/></Types>"#;
    let insert = |i, frag: &'static str, ns: BTreeMap<String, String>| {
        move |d: Document| {
            d.root()
                .unwrap()
                .insert_fragment(i, frag.as_bytes(), &ns)
                .map(|_| ())
        }
    };
    edit(
        ct,
        insert(
            1,
            r#"<Override PartName="/x.xml" ContentType="t"/>"#,
            ns(&[]),
        ),
        &ct.replacen(
            "</Types>",
            r#"<Override PartName="/x.xml" ContentType="t"/></Types>"#,
            1,
        ),
    );
    // An element meant to be in no namespace under a default namespace gets
    // xmlns="".
    edit(
        ct,
        insert(1, "<x/>", ns(&[("", "")])),
        &ct.replacen("</Types>", r#"<x xmlns=""/></Types>"#, 1),
    );
    // Unprefixed fragment for a namespace bound to a prefix in scope.
    edit(
        r#"<p:r xmlns:p="urn:p"/>"#,
        insert(0, "<c><d/></c>", ns(&[("", "urn:p")])),
        r#"<p:r xmlns:p="urn:p"><p:c><p:d/></p:c></p:r>"#,
    );
}

#[test]
fn remove_and_replace() {
    edit(
        &slide(),
        |d| must_select1(d, "//p:sp[2]").remove(),
        &replaced(
            r#"<p:sp><p:nvSpPr><p:cNvPr id="3" name="Other"/></p:nvSpPr><p:spPr/></p:sp>"#,
            "",
        ),
    );
    edit(
        &slide(),
        |d| {
            let ext = must_select1(d, "//a:ext");
            ext.parent()
                .unwrap()
                .replace_with_fragment(ext, br#"<a:ext cx="1" cy="2"/>"#, &ns(&[]))
                .map(|_| ())
        },
        &replaced(
            r#"<a:ext cx="10" cy="20"></a:ext>"#,
            r#"<a:ext cx="1" cy="2"/>"#,
        ),
    );
}

#[test]
fn empty_form_changes() {
    // Removing the only child keeps the pair form; adding a child to a
    // self-closing element turns it into a pair.
    edit(
        r#"<r><a><b/></a><c x="1" /></r>"#,
        |d| {
            let kids = d.root().unwrap().elements();
            kids[0].elements()[0].remove()?;
            kids[1].insert_fragment(0, b"<d/>", &ns(&[])).map(|_| ())
        },
        r#"<r><a></a><c x="1" ><d/></c></r>"#,
    );
}

#[test]
fn set_text() {
    edit(
        "<r><t>old</t></r>",
        |d| d.root().unwrap().elements()[0].set_text("a < b & c"),
        "<r><t>a &lt; b &amp; c</t></r>",
    );
}

#[test]
fn find() {
    let root = must_parse(&slide()).root().unwrap();
    assert_eq!(root.find_all(NS_P, "sp").len(), 2);
    assert_eq!(root.find(NS_A, "off").unwrap().name(), "a:off");
    assert_eq!(root.find_q_name("p:cNvPr").len(), 2);
    // Namespace matching ignores the prefix actually used.
    let d2 = must_parse(&format!(r#"<x:sld xmlns:x="{NS_P}"><x:sp/></x:sld>"#));
    assert_eq!(d2.root().unwrap().find_all(NS_P, "sp").len(), 1);
}

#[test]
fn select() {
    let d = must_parse(&slide());
    let cases = [
        ("/p:sld/p:cSld/p:spTree/p:sp", 2),
        ("/p:sld/p:cSld/p:spTree/p:sp[2]", 1),
        ("//p:cNvPr[@id='3']", 1),
        ("//p:cNvPr[@name]", 2),
        ("p:sp/p:spPr", 2),
        ("//a:off[1]", 1),
        ("//*[@id]", 2),
        ("//p:sp[3]", 0),
    ];
    for (sel, want) in cases {
        assert_eq!(d.select(sel).unwrap().len(), want, "{sel}");
    }
    for bad in ["", "//p:sp[0]", "//p:sp[", "/1x"] {
        assert!(d.select(bad).is_err(), "{bad}");
    }
}

#[test]
fn lookup() {
    let d = must_parse(
        r#"<r xmlns="urn:d" xmlns:a="urn:a"><b:x xmlns:b="urn:a" xmlns:a="urn:other"><y xmlns=""/></b:x></r>"#,
    );
    let r = d.root().unwrap();
    let x = r.elements()[0];
    let y = x.elements()[0];
    assert_eq!(x.lookup_namespace("urn:a"), Some("b"), "a is shadowed");
    assert_eq!(y.lookup_prefix(""), None, "default namespace undeclared");
    assert_eq!((x.space(), r.space(), y.space()), ("urn:a", "urn:d", ""));
}

#[test]
fn data() {
    let kids = must_parse("<r>a&amp;b\r\nc<x/><![CDATA[<d>]]></r>")
        .root()
        .unwrap()
        .children();
    assert_eq!(kids[0].data(), "a&b\nc");
    assert_eq!(kids[1].data(), "");
    assert_eq!(kids[2].data(), "<d>");
}

#[test]
fn rename() {
    let d = must_parse(r#"<w:r xmlns:w="u"><w:t xml:space="preserve"> a </w:t><w:t/></w:r>"#);
    let ts = d.root().unwrap().elements();
    for e in &ts {
        e.rename("delText").unwrap();
    }
    assert_eq!(
        String::from_utf8(d.bytes()).unwrap(),
        r#"<w:r xmlns:w="u"><w:delText xml:space="preserve"> a </w:delText><w:delText/></w:r>"#
    );
    assert_eq!((ts[0].space(), ts[0].local()), ("u", "delText"));
    assert!(ts[0].rename("a:b").is_err());
    d.root().unwrap().children()[0].rename("x").unwrap(); // an element
}

#[test]
fn start_tag_without() {
    let p = must_parse(r#"<w:p xmlns:w="u" xmlns:x="v" a='1'  x:id="bad" b="2" ><w:r/></w:p>"#)
        .root()
        .unwrap();
    assert_eq!(
        *p.start_tag_without(&mut |_| false),
        *br#"<w:p xmlns:w="u" xmlns:x="v" a='1'  x:id="bad" b="2" >"#
    );
    let mut skip_id = |q: &str| q == "x:id";
    let before = p.start_tag_without(&mut skip_id);
    assert_eq!(*before, *br#"<w:p xmlns:w="u" xmlns:x="v" a='1' b="2" >"#);
    p.set_attr("x:id", "good").unwrap();
    assert_eq!(p.start_tag_without(&mut skip_id), before);
    p.set_attr("c", "3").unwrap();
    assert_ne!(p.start_tag_without(&mut skip_id), before);
}

#[test]
fn new_text_empty() {
    let n = new_text("");
    assert_eq!(n.data(), "");
    assert!(n.raw().is_empty());
}

/// NewRaw keeps the bytes it is given, checked as one node of its kind.
#[test]
fn raw_nodes() {
    let r = must_parse("<r/>").root().unwrap();
    for (kind, raw) in [
        (Kind::TextNode, "t &amp; u"),
        (Kind::CommentNode, "<!--x-->"),
        (Kind::PINode, "<?p q?>"),
        (Kind::CDataNode, "<![CDATA[a<b]]>"),
    ] {
        // CDATA stands outside an element here, as in Go.
        match new_raw(kind, raw.as_bytes()) {
            Ok(n) => r.append_child(n).unwrap(),
            Err(e) => assert_eq!(
                (kind, e.to_string().contains("CDATA section outside")),
                (Kind::CDataNode, true)
            ),
        }
    }
    assert_eq!(r.bytes(), b"<r>t &amp; u<!--x--><?p q?></r>");
    assert_eq!(r.children()[0].span(), None);
    assert_eq!(r.children()[2].name(), "p");
    let err = |kind, raw: &str| new_raw(kind, raw.as_bytes()).unwrap_err().to_string();
    assert_eq!(
        err(Kind::TextNode, "<a/>"),
        r#"tree: "<a/>" is not a single text node"#
    );
    assert_eq!(
        err(Kind::TextNode, ""),
        r#"tree: "" is not a single text node"#
    );
    assert_eq!(
        err(Kind::ElementNode, "<a/>"),
        "tree: NewRaw cannot build a element node"
    );
}

/// Nodes know the document they were parsed with, of the same text or not.
#[test]
fn span_in() {
    let src = "<r><a/></r>";
    let (d, other) = (parse_string(src).unwrap(), parse_string(src).unwrap());
    let a = d.root().unwrap().elements()[0];
    a.remove().unwrap();
    assert_eq!(a.span_in(d), Some((3, 7)));
    assert_eq!(a.span_in(other), None);
    assert_eq!(new_text("x").span_in(d), None);
}

/// Cutting a text shares its bytes instead of keeping the rest again.
#[test]
fn a_cut_text_is_shared() {
    for text in ["abcdefghij".repeat(100), "a&amp;b&lt;".repeat(100)] {
        let d = parse_string(keep(format!("<r><a>{text}</a><b/></r>"))).unwrap();
        let a = d.root().unwrap().first_child().unwrap();
        let b = a.next_sibling().unwrap();
        let raw = a.first_child().unwrap().raw_string();
        let all = a.text().into_owned();
        b.set_text_from(&all[2..], a).unwrap();
        a.set_text(&all[..2]).unwrap();
        assert_eq!(a.text() + &*b.text(), all.as_str());
        let within = |n: Node| {
            let s = n
                .first_child()
                .unwrap()
                .raw_string()
                .as_bytes()
                .as_ptr_range();
            let r = raw.as_bytes().as_ptr_range();
            r.start <= s.start && s.end <= r.end
        };
        assert!(within(a) && within(b));
    }
}
