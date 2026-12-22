use crate::*;
use gostd::Result;

/// Writes down what a visitor can read of each node.
#[derive(Default)]
struct Log {
    out: Vec<String>,
    st: NSStack,
}

impl Visitor for Log {
    fn start(&mut self, n: Node) -> Result<()> {
        self.st.push(n);
        let mut decls = Vec::new();
        n.declarations(&mut |p, uri| decls.push((p.to_string(), uri.to_string())));
        self.out.push(format!(
            "start {} {} {} {:?} {:?} {:?} {} {:?} {:?}",
            n.name(),
            n.prefix(),
            n.local(),
            n.span().unwrap().0,
            n.attrs_seq().collect::<Vec<_>>(),
            n.attr_names_seq().collect::<Vec<_>>(),
            n.has_attrs(),
            decls,
            (
                self.st.space(n),
                n.attr("a"),
                self.st.attr_ns(n, "u1", "b"),
                self.st.attr_ns(n, "", "a")
            ),
        ));
        Ok(())
    }
    fn end(&mut self, n: Node) -> Result<()> {
        let tag = String::from_utf8(n.end_tag().into_owned()).unwrap();
        self.out.push(format!(
            "end {} {:?} {tag:?} {}",
            n.name(),
            n.span().unwrap(),
            self.st.space(n)
        ));
        self.st.pop();
        if n.name() == "stop" {
            Err(gostd::errors::new("stopped"))
        } else {
            Ok(())
        }
    }
    fn leaf(&mut self, n: Node) -> Result<()> {
        self.out.push(format!(
            "leaf {:?} {} {:?} {:?} {:?}",
            n.kind(),
            n.name(),
            n.span().unwrap(),
            n.data(),
            n.raw_string()
        ));
        Ok(())
    }
}

/// Log of a borrowed scan.
#[derive(Default)]
struct BorrowedLog<'a> {
    out: Vec<String>,
    st: ScanStack<'a>,
}

impl<'a> ScanVisitor<'a> for BorrowedLog<'a> {
    fn start(&mut self, n: ScanNode<'a>) -> Result<()> {
        self.st.push(n);
        self.out.push(format!(
            "start {} {} {} {:?} {:?} {:?} {} {:?} {:?}",
            n.name(),
            n.prefix(),
            n.local(),
            n.span().0,
            n.attrs_seq().collect::<Vec<_>>(),
            n.attr_names_seq().collect::<Vec<_>>(),
            n.has_attrs(),
            n.declarations().collect::<Vec<_>>(),
            (
                self.st.space(n),
                n.attr("a"),
                self.st.attr_ns(n, "u1", "b"),
                self.st.attr_ns(n, "", "a")
            ),
        ));
        assert_eq!(n.end_tag(), "");
        Ok(())
    }
    fn end(&mut self, n: ScanNode<'a>) -> Result<()> {
        self.out.push(format!(
            "end {} {:?} {:?} {}",
            n.name(),
            n.span(),
            n.end_tag(),
            self.st.space(n)
        ));
        self.st.pop();
        if n.name() == "stop" {
            Err(gostd::errors::new("stopped"))
        } else {
            Ok(())
        }
    }
    fn leaf(&mut self, n: ScanNode<'a>) -> Result<()> {
        self.out.push(format!(
            "leaf {:?} {} {:?} {:?} {:?}",
            n.kind(),
            n.name(),
            n.span(),
            n.data(),
            n.raw()
        ));
        Ok(())
    }
}

/// A borrowed scan reports what a scan does, and fails as it does.
#[test]
fn agrees_with_scan() {
    let deep = "<a>".repeat(600);
    for src in [
        "\u{feff}<?xml version=\"1.0\"?><!DOCTYPE r><!-- c -->\n<r/>\n<?go now?>",
        "<r a = '1&amp;2'\n b=\"&#10;x\"  >t&lt;\r\n<![CDATA[<d>]]><p:x xmlns:p='u1' p:b='q&quot;' xmlns=\"d&amp;1\" a=\"/>\"/><y></y ></r\n>",
        "<r xmlns='d' xmlns:p='u1'><c xmlns='' p:b='1'><e/></c><p:c p:b='' a=''>é</p:c></r>",
        "<r><!-- </r> --><?p </r>?></r>",
        "<r><a/><stop/><b/></r>",
        "<r><stop>x</stop></r>",
        "<r><a></r>",
        "<r>&no;</r>",
        "<r a='1' a='2'/>",
        "<r><p:a/></r>",
        "<r/><r/>",
        "",
        "<r",
        &deep,
    ] {
        let (mut want, mut got) = (Log::default(), BorrowedLog::default());
        let (a, b) = (
            scan(src.as_bytes(), &mut want),
            scan_borrowed(src, &mut got),
        );
        assert_eq!(got.out, want.out, "{src}");
        assert_eq!(
            b.map_err(|e| e.to_string()),
            a.map_err(|e| e.to_string()),
            "{src}"
        );
    }
}
