use crate::edit_test::must_select1;
use crate::*;
use gostd::Result;

const SRC: &str = "<a xmlns:p=\"u\" p:x=\"1\" y=\"a&amp;b\" z=''>\r\n<b p:x=\"2\"/><c/></a>";

/// Checks that AttrSpan is the raw value's span of every attribute of n,
/// and returns how many there are.
fn check_spans(n: Node) -> usize {
    for a in n.attrs() {
        let (start, end) = n.attr_span(a.name).unwrap();
        let (start, end) = (start as usize, end as usize);
        assert_eq!(
            &SRC[start..end],
            n.attr_raw(a.name).unwrap(),
            "{} {}",
            n.name(),
            a.name
        );
        assert!(matches!(SRC.as_bytes()[start - 1], b'"' | b'\''));
    }
    assert_eq!(n.attr_span("nope"), None);
    n.attrs().len()
}

struct SpanVisitor(usize);

impl Visitor for SpanVisitor {
    fn start(&mut self, n: Node) -> Result<()> {
        self.0 += check_spans(n);
        Ok(())
    }
    fn end(&mut self, n: Node) -> Result<()> {
        self.0 += check_spans(n);
        Ok(())
    }
    fn leaf(&mut self, _: Node) -> Result<()> {
        Ok(())
    }
}

/// Spans of every node of a parsed and a scanned document, and none for
/// built nodes and once the attributes change.
#[test]
fn attr_span() {
    let doc = parse_string(SRC).unwrap();
    doc.root().unwrap().walk(&mut |n| {
        if n.kind() == Kind::ElementNode {
            check_spans(n);
        }
        true
    });
    let mut v = SpanVisitor(0);
    scan_string(SRC, &mut v).unwrap();
    assert_eq!(v.0, 10);

    let b = must_select1(doc, "//b");
    b.set_attr("p:x", "3").unwrap();
    assert_eq!(b.attr_span("p:x"), None);
    assert_eq!(new_element("", "", "e").unwrap().attr_span("x"), None);
    assert_eq!(new_text("t").attr_span("x"), None);
}
