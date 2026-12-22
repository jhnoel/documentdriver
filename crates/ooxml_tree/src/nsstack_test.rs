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
