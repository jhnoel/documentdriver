use crate::*;
use ooxml_tree::{ScanNode, ScanStack, ScanVisitor};

/// Hyperlink is one <hyperlink> of a worksheet's <hyperlinks> element,
/// its attributes decoded (CT_Hyperlink: ref, r:id, location, tooltip,
/// display; nothing else is defined).
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Hyperlink {
    /// Ref is hyperlink@ref as stored; Area is it parsed
    /// (formula.ParseArea, normalised) and AreaOK whether it parsed.
    pub ref_: String,
    pub area: xlsx_formula::Range,
    pub area_ok: bool,
    /// RID is the r:id attribute (the relationships namespace of either
    /// flavour, found by namespace, not by prefix); "" when absent.
    pub rid: String,
    /// Location, Display and Tooltip are the attributes, "" when absent.
    pub location: String,
    pub display: String,
    pub tooltip: String,
    /// Start and End are the element's byte span in the xml Hyperlinks
    /// read (0 in an Index).
    pub start: i64,
    pub end: i64,
}

/// hyperlinkOf reads the attributes of a <hyperlink> start tag n, its
/// namespace scope pushed on ns.
pub(crate) fn hyperlink_of(ns: &ScanStack, n: ScanNode) -> Hyperlink {
    let ref_ = attr(n, "ref").into_owned();
    let area = xlsx_formula::parse_area(&ref_);
    let rid = ns
        .attr_ns(n, xlsx_sml::NS_REL, "id")
        .or_else(|| ns.attr_ns(n, xlsx_sml::NS_REL_STRICT, "id"));
    Hyperlink {
        ref_,
        area: area.unwrap_or_default(),
        area_ok: area.is_some(),
        rid: rid.unwrap_or_default().into_owned(),
        location: attr(n, "location").into_owned(),
        display: attr(n, "display").into_owned(),
        tooltip: attr(n, "tooltip").into_owned(),
        start: 0,
        end: 0,
    }
}

impl Index {
    /// Hyperlinks returns the worksheet's hyperlinks in document order
    /// (hyperlinks/hyperlink in either main namespace; other children are
    /// skipped).
    pub fn hyperlinks(&self) -> Vec<Hyperlink> {
        self.hyperlinks.borrow().clone()
    }
}

/// HyperlinkList is a <hyperlinks> element read by ReadHyperlinks: where
/// its content ends (the start of its end tag; the end of the element for
/// a self-closing one, which then has no content) and its hyperlinks.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct HyperlinkList {
    pub content_end: i64,
    /// Empty is true for a self-closing <hyperlinks/>.
    pub empty: bool,
    pub links: Vec<Hyperlink>,
}

/// ReadHyperlinks reads xml, one <hyperlinks> element of a worksheet as
/// edit.Sheet.Element gives it, in the scope of decls (the worksheet
/// root's namespace declarations as written, " xmlns=... xmlns:r=..."),
/// so that an r:id whose prefix the root declares resolves. Spans are
/// offsets into xml. Errors: xml that is not one well-formed element, a
/// root other than hyperlinks, or a child of it other than hyperlink.
pub fn read_hyperlinks(xml: &str, decls: &str) -> std::result::Result<HyperlinkList, gostd::Error> {
    let head = format!("<w{decls}>");
    let doc = format!("{head}{xml}</w>");
    let mut v = LinkVisitor {
        base: head.len() as i64,
        ..Default::default()
    };
    ooxml_tree::scan_borrowed(&doc, &mut v)?;
    if let Some(err) = v.err {
        return Err(err);
    }
    if v.roots != 1 {
        return Err(gostd::errors::new("sheet: not one hyperlinks element"));
    }
    Ok(v.list)
}

/// linkVisitor is ReadHyperlinks' scan: the wrapper at depth 1, the
/// hyperlinks element at depth 2, its hyperlink children at depth 3.
#[derive(Clone, Debug, Default)]
pub(crate) struct LinkVisitor<'a> {
    pub(crate) ns: ScanStack<'a>,
    pub(crate) depth: i64,
    pub(crate) base: i64,
    pub(crate) roots: i64,
    pub(crate) cur: Hyperlink,
    pub(crate) list: HyperlinkList,
    pub(crate) err: Option<gostd::Error>,
}

impl<'a> ScanVisitor<'a> for LinkVisitor<'a> {
    /// start records the hyperlinks root and reads each hyperlink's
    /// attributes.
    fn start(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        self.ns.push(n);
        self.depth += 1;
        match self.depth {
            2 => {
                self.roots += 1;
                if n.local() != "hyperlinks" {
                    self.err = Some(gostd::errorf!(
                        "sheet: {} is not a hyperlinks element",
                        n.local()
                    ));
                }
            }
            3 => {
                if n.local() != "hyperlink" {
                    self.err = Some(gostd::errorf!(
                        "sheet: unexpected hyperlinks child {}",
                        n.local()
                    ));
                }
                self.cur = hyperlink_of(&self.ns, n);
            }
            _ => {}
        }
        Ok(())
    }

    /// end records a hyperlink's span and the root's content end.
    fn end(&mut self, n: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        let (start, end) = n.span();
        match self.depth {
            2 => {
                let et = n.end_tag();
                self.list.empty = et.is_empty();
                self.list.content_end = end - self.base - et.len() as i64;
            }
            3 => {
                (self.cur.start, self.cur.end) = (start - self.base, end - self.base);
                self.list.links.push(std::mem::take(&mut self.cur));
            }
            _ => {}
        }
        self.depth -= 1;
        self.ns.pop();
        Ok(())
    }

    /// leaf ignores text and comments: only elements matter.
    fn leaf(&mut self, _: ScanNode<'a>) -> std::result::Result<(), gostd::Error> {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const REL: &str =
        r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships""#;
    const REL_STRICT: &str =
        r#" xmlns:s="http://purl.oclc.org/ooxml/officeDocument/relationships""#;
    const MAIN: &str = r#""http://schemas.openxmlformats.org/spreadsheetml/2006/main""#;

    /// Spans, decoded attributes and r:id found by namespace (declared on the
    /// root, on the element, Strict), and the content end of an open and a
    /// self-closing element.
    #[test]
    fn reads_hyperlinks() {
        let want = [
            (
                r#"<hyperlink ref="A1" r:id="rId1" display="a &amp; b"/>"#,
                "A1",
                "rId1",
                "",
                "a & b",
                "",
            ),
            (
                r#"<hyperlink xmlns:q="http://schemas.openxmlformats.org/officeDocument/2006/relationships" ref="B2:c3" q:id="rId2" location="'S 1'!A1" tooltip="t"></hyperlink>"#,
                "B2:c3",
                "rId2",
                "'S 1'!A1",
                "",
                "t",
            ),
            (
                r#"<hyperlink ref="D4" s:id="rId3" x:id="no"/>"#,
                "D4",
                "rId3",
                "",
                "",
                "",
            ),
            (r#"<hyperlink ref="nope"/>"#, "nope", "", "", "", ""),
        ];
        let xml = format!(
            "<hyperlinks><!-- c -->{}{}{}{}</hyperlinks>",
            want[0].0, want[1].0, want[2].0, want[3].0
        );
        let list = read_hyperlinks(
            &xml,
            &format!(r#" xmlns={MAIN}{REL}{REL_STRICT} xmlns:x="u""#),
        )
        .unwrap();
        assert!(!list.empty);
        assert_eq!(&xml[list.content_end as usize..], "</hyperlinks>");
        assert_eq!(list.links.len(), 4);
        for (h, w) in list.links.iter().zip(want) {
            let span = &xml[h.start as usize..h.end as usize];
            assert_eq!(
                (
                    span,
                    h.ref_.as_str(),
                    h.rid.as_str(),
                    h.location.as_str(),
                    h.display.as_str(),
                    h.tooltip.as_str()
                ),
                w
            );
        }
        assert!(list.links[1].area_ok && !list.links[3].area_ok);
        assert_eq!(list.links[1].area.string(), "B2:C3");

        let xml = "<x:hyperlinks />";
        let list = read_hyperlinks(xml, &format!(" xmlns:x={MAIN}")).unwrap();
        assert!(
            list.empty && list.content_end == xml.len() as i64 && list.links.is_empty(),
            "{list:?}"
        );
        for bad in [
            "<mergeCells/>",
            r#"<hyperlinks><mergeCell ref="A1"/></hyperlinks>"#,
            "<hyperlinks/><hyperlinks/>",
            "<hyperlinks>",
        ] {
            assert!(read_hyperlinks(bad, REL).is_err(), "{bad}");
        }
    }
}
