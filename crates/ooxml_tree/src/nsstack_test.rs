use crate::*;
use gostd::Result;
use std::collections::BTreeMap;

const STRICT_MAIN: &str = "http://purl.oclc.org/ooxml/spreadsheetml/main";
const REL_URI: &str = "http://schemas.openxmlformats.org/officeDocument/2006/relationships";

/// Drives an NSStack the way a Scan visitor does: push in start, pop in end.
struct NsScan<'a> {
    st: NSStack,
    on_start: &'a mut dyn FnMut(&NSStack, Node),
}

impl Visitor for NsScan<'_> {
    fn start(&mut self, n: Node) -> Result<()> {
        self.st.push(n);
        (self.on_start)(&self.st, n);
        Ok(())
    }
    fn end(&mut self, _: Node) -> Result<()> {
        self.st.pop();
        Ok(())
    }
    fn leaf(&mut self, _: Node) -> Result<()> {
        Ok(())
    }
}

/// Prefix shadowing, the default namespace (including xmlns=""), the Strict
/// namespaces and attribute lookup by namespace.
#[test]
fn ns_stack() {
    let src = keep(format!(
        concat!(
            r#"<a xmlns:p="u1" xmlns="d1" xmlns:r="{}" xmlns:s="{}">"#,
            r#"<b xmlns:p="u2"><c p:x="a" y="b" r:id="42" s:z="1"/></b>"#,
            r#"<d xmlns=""><e/></d></a>"#
        ),
        REL_URI, STRICT_MAIN
    ));
    let mut st = NSStack::default();
    assert_eq!(st.lookup("p"), None);
    st.pop(); // a no-op, never a panic

    let mut seen = BTreeMap::new();
    let mut on_start = |st: &NSStack, n: Node| {
        seen.insert(n.name(), st.space(n));
        match n.name() {
            "a" => assert_eq!((st.lookup("p"), st.lookup("")), (Some("u1"), Some("d1"))),
            "b" => assert_eq!(st.lookup("p"), Some("u2")),
            "c" => {
                assert_eq!(st.attr_ns(n, REL_URI, "id").unwrap(), "42");
                assert_eq!(st.attr_ns(n, STRICT_MAIN, "z").unwrap(), "1");
                assert_eq!(st.attr_ns(n, "", "y").unwrap(), "b");
                assert_eq!(st.attr_ns(n, REL_URI, "x"), None);
                assert_eq!(st.attr_ns(n, "", "id"), None);
            }
            "e" => assert_eq!(st.lookup(""), None),
            _ => {}
        }
        assert_eq!(st.lookup("xml"), Some(XML_NAMESPACE));
    };
    scan_string(
        src,
        &mut NsScan {
            st,
            on_start: &mut on_start,
        },
    )
    .unwrap();
    assert_eq!(
        seen,
        BTreeMap::from([("a", "d1"), ("b", "d1"), ("c", "d1"), ("d", ""), ("e", "")])
    );
}

/// An element cut from a document resolves the prefixes declared around it.
#[test]
fn parses_within_namespaces() {
    let src = "<a xmlns:q='own' p:x='1' q:y='2'><p:b/></a>";
    let d = parse_string_within(src, &[("p", "outer"), ("q", "shadowed")]).unwrap();
    let root = d.root().unwrap();
    assert_eq!(root.first_child().unwrap().space(), "outer");
    assert_eq!(root.lookup_prefix("q"), Some("own"));
    assert_eq!(d.node().raw_string(), src);
    assert!(parse_string_within(src, &[]).is_err());
}

/// Names in long namespaces are compared without reading them each time.
#[test]
fn a_long_namespace_is_read_once() {
    let uri = "u".repeat(2_000_000);
    for n in [2, 5] {
        let attrs: String = (0..n).map(|i| format!(" p:a{i}='' q:a{i}=''")).collect();
        let elements = format!("<e{attrs}/>").repeat(20_000);
        let doc = format!("<r xmlns:p='{uri}' xmlns:q='{uri}q'>{elements}</r>");
        let begun = std::time::Instant::now();
        check(doc.as_bytes()).unwrap();
        let took = begun.elapsed();
        assert!(took.as_secs() < 5, "{n}: {took:?}");
    }
}

/// Duplicate attributes are found by the namespace, whatever the prefix and
/// however it is written, among few and many attributes.
#[test]
fn duplicate_attributes() {
    for more in [0, 20] {
        let other: String = (0..more).map(|i| format!(" p:b{i}=''")).collect();
        let doc =
            |decls: &str, attrs: &str| format!("<a xmlns:p='u' {decls}><e{other}{attrs}/></a>");
        for (decls, attrs, uri) in [
            ("xmlns:q='&#117;'", " p:a='' q:a=''", Some("u")),
            ("xmlns:q='v'", " p:a='' q:a=''", None),
            ("xmlns:q='v'", " p:a='' xmlns:q='u' q:a=''", Some("u")),
            ("xmlns:q='u'", " p:a='' xmlns:q='v' q:a=''", None),
            ("xmlns:q='1'", " p:a='' q:a='' xml:a=''", None),
        ] {
            let got = check(doc(decls, attrs).as_bytes()).map_err(|e| e.to_string());
            let want = uri.map(|u| format!("xml: <e>: duplicate attribute {{{u}}}a"));
            assert_eq!(got.err(), want, "{decls} {attrs}");
        }
    }
}
