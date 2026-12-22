use crate::*;
use ooxml_xmlscan::Edit;

/// LinkSpec is one <hyperlink> to write: Ref its range as the sheet
/// stores it ("A1", "B2:C3"), RID its relationship id, and Location,
/// Display and Tooltip its attributes; "" leaves an attribute out.
#[derive(Clone, Debug, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct LinkSpec {
    pub ref_: String,
    pub rid: String,
    pub location: String,
    pub display: String,
    pub tooltip: String,
}

/// LinkElement returns spec as a <hyperlink> element in the sheet's
/// element prefix p ("" or "x:"), its attributes in the schema's order
/// (ref, r:id, location, tooltip, display) and escaped. relPrefix is the
/// prefix bound to relNS (the sheet's relationships namespace) where the
/// element goes; "" when none is, and the element then declares
/// xmlns:r itself, as some writers do. With wrap, the element is
/// returned inside a new <hyperlinks> element of its own.
pub fn link_element(
    p: &str,
    rel_prefix: &str,
    rel_ns: &str,
    spec: &LinkSpec,
    wrap: bool,
) -> std::result::Result<String, gostd::Error> {
    let mut w = ooxml_splice::Writer::default();
    if wrap {
        w.start(&format!("{p}hyperlinks"));
    }
    w.start(&format!("{p}hyperlink"));
    let mut rel_prefix = rel_prefix;
    if !spec.rid.is_empty() && rel_prefix.is_empty() {
        rel_prefix = "r";
        w.attr("xmlns:r", rel_ns);
    }
    w.attr("ref", &spec.ref_);
    let id = format!("{rel_prefix}:id");
    for (name, value) in [
        (id.as_str(), &spec.rid),
        ("location", &spec.location),
        ("tooltip", &spec.tooltip),
        ("display", &spec.display),
    ] {
        if !value.is_empty() {
            w.attr(name, value);
        }
    }
    w.end();
    if wrap {
        w.end();
    }
    w.string()
}

/// RelPrefix returns the prefix the start tags tags (in scope order,
/// outermost first; each a whole start tag or "<w"+declarations+">")
/// bind to a relationships namespace (sml.IsRel) last, and that
/// namespace; "" and sml.NSRel when none does.
pub fn rel_prefix(tags: &[&str]) -> (String, String) {
    let (mut prefix, mut ns) = (String::new(), xlsx_sml::NS_REL.to_string());
    for tag in tags {
        let t = match ooxml_xmlscan::next(tag, 0) {
            Ok(t) if t.is_element() => t,
            _ => continue,
        };
        for a in ooxml_xmlscan::attrs(tag, t) {
            if let Some(p) = a.name(tag).strip_prefix("xmlns:").filter(|p| !p.is_empty()) {
                let value = a.value(tag);
                if xlsx_sml::is_rel(&value) {
                    (prefix, ns) = (p.to_string(), value.into_owned());
                }
            }
        }
    }
    (prefix, ns)
}

/// LinksInside returns the indexes of links whose range lies inside rows
/// r1..r2, columns c1..c2 of sheet, in order. A link whose range
/// intersects the rectangle without lying inside it is a Rejection
/// (operation_failed at at, detail its range): Excel keeps one hyperlink
/// per cell, and the tool does not cut one. A link whose range does not
/// parse is left alone (a defect the input had; contract section 10).
pub fn links_inside(
    links: &[xlsx_sheet::Hyperlink],
    sheet_name: &str,
    r1: i64,
    c1: i64,
    r2: i64,
    c2: i64,
) -> std::result::Result<Vec<i64>, gostd::Error> {
    let mut inside = Vec::new();
    for (i, h) in links.iter().enumerate() {
        if !h.area_ok {
            continue;
        }
        let (a, b, c, d) = h.area.bounds();
        if a > r2 || c < r1 || b > c2 || d < c1 {
            continue;
        }
        if a < r1 || c > r2 || b < c1 || d > c2 {
            let msg = "the range cuts a hyperlink: give a range that holds it whole, or none of it";
            return Err(Rejection {
                detail: xlsx_model::area(sheet_name, a, b, c, d),
                ..refuse(cli::CODE_OPERATION_FAILED, "at", msg)
            }
            .into());
        }
        inside.push(i as i64);
    }
    Ok(inside)
}

/// SpliceLinks returns the <hyperlinks> element xml (as
/// edit.Sheet.Element gives it, "" for none; list is its
/// sheet.ReadHyperlinks) with the links at the indexes remove taken out
/// and add (a <hyperlink> element, "" for none) put in: where the first
/// removed link was, or after the last link when none is removed. When
/// xml is "" or a self-closing <hyperlinks/> (which holds nothing),
/// the result is wrapped (add inside a <hyperlinks> element of its own,
/// LinkElement with wrap). The result is "" when no link is left; the
/// bytes of every other link and of the element's own tags are kept.
pub fn splice_links(
    xml: &str,
    list: &xlsx_sheet::HyperlinkList,
    remove: &[i64],
    add: &str,
    wrapped: &str,
) -> std::result::Result<String, gostd::Error> {
    if xml.is_empty() || list.empty {
        return Ok(if add.is_empty() { "" } else { wrapped }.to_string());
    }
    if remove.len() == list.links.len() && add.is_empty() {
        return Ok(String::new());
    }
    let mut add = add;
    let mut edits = Vec::with_capacity(remove.len() + 1);
    for &i in remove {
        let h = &list.links[i as usize];
        edits.push(Edit {
            start: h.start,
            end: h.end,
            text: std::mem::take(&mut add).to_string(),
        });
    }
    if !add.is_empty() {
        edits.push(Edit {
            start: list.content_end,
            end: list.content_end,
            text: add.to_string(),
        });
    }
    ooxml_xmlscan::apply(xml, &mut edits)
}

#[cfg(test)]
mod tests {
    use super::*;
    use xlsx_sml::{NS_MAIN, NS_REL, NS_REL_STRICT};

    fn spec(ref_: &str, rid: &str) -> LinkSpec {
        LinkSpec {
            ref_: ref_.into(),
            rid: rid.into(),
            ..LinkSpec::default()
        }
    }

    /// Attributes in the schema's order, escaped; an r:id in the prefix
    /// bound in scope, or with its own declaration.
    #[test]
    fn link_element_attributes() {
        for (p, rp, spec, want) in [
            (
                "",
                "r",
                LinkSpec {
                    display: r#"a"<&>"#.into(),
                    tooltip: "t".into(),
                    ..spec("A1", "rId2")
                },
                r#"<hyperlink ref="A1" r:id="rId2" tooltip="t" display="a&quot;&lt;&amp;&gt;"/>"#
                    .to_string(),
            ),
            (
                "x:",
                "",
                spec("B2:C3", "rId1"),
                format!(r#"<x:hyperlink xmlns:r="{NS_REL}" ref="B2:C3" r:id="rId1"/>"#),
            ),
            (
                "",
                "",
                LinkSpec {
                    location: "'Q 1'!A1".into(),
                    ..spec("A1", "")
                },
                r#"<hyperlink ref="A1" location="'Q 1'!A1"/>"#.to_string(),
            ),
        ] {
            assert_eq!(link_element(p, rp, NS_REL, &spec, false).unwrap(), want);
        }
    }

    /// The innermost binding of a relationships namespace.
    #[test]
    fn rel_prefix_innermost() {
        let root = format!(r#"<w xmlns="{NS_MAIN}" xmlns:r="{NS_REL}">"#);
        assert_eq!(
            rel_prefix(&[&root, "<hyperlinks>"]),
            ("r".into(), NS_REL.into())
        );
        let own = format!(r#"<hyperlinks xmlns:s="{NS_REL_STRICT}">"#);
        assert_eq!(
            rel_prefix(&[&root, &own]),
            ("s".into(), NS_REL_STRICT.into())
        );
        assert_eq!(
            rel_prefix(&[&format!(r#"<w xmlns="{NS_MAIN}">"#), ""]),
            (String::new(), NS_REL.into())
        );
    }

    /// Removal and insertion keep every other byte; the new link goes
    /// where the first removed one was, or last; an emptied element goes;
    /// a self-closing one opens.
    #[test]
    fn splice_links_bytes() {
        let decls = format!(r#" xmlns:r="{NS_REL}""#);
        let xml = r#"<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/><hyperlink ref='B2' location="S!A1"/> <hyperlink ref="C3"/></hyperlinks>"#;
        let list = xlsx_sheet::read_hyperlinks(xml, &decls).unwrap();
        let n = r#"<hyperlink ref="Z9"/>"#;
        let cases: [(&[i64], &str, &str); 5] = [
            (
                &[],
                n,
                r#"<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/><hyperlink ref='B2' location="S!A1"/> <hyperlink ref="C3"/><hyperlink ref="Z9"/></hyperlinks>"#,
            ),
            (
                &[1],
                n,
                r#"<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/><hyperlink ref="Z9"/> <hyperlink ref="C3"/></hyperlinks>"#,
            ),
            (
                &[0, 2],
                n,
                r#"<hyperlinks>  <hyperlink ref="Z9"/><hyperlink ref='B2' location="S!A1"/> </hyperlinks>"#,
            ),
            (
                &[1],
                "",
                r#"<hyperlinks>  <hyperlink ref="A1" r:id="rId1"/> <hyperlink ref="C3"/></hyperlinks>"#,
            ),
            (&[0, 1, 2], "", ""),
        ];
        for (remove, add, want) in cases {
            assert_eq!(
                splice_links(xml, &list, remove, add, "unused").unwrap(),
                want
            );
        }
        let wrapped = link_element("x:", "", NS_REL, &spec("Z9", ""), true).unwrap();
        assert_eq!(
            wrapped,
            r#"<x:hyperlinks><x:hyperlink ref="Z9"/></x:hyperlinks>"#
        );
        assert_eq!(
            splice_links("", &Default::default(), &[], n, &wrapped).unwrap(),
            wrapped
        );
        let empty = "<x:hyperlinks/>";
        let el = xlsx_sheet::read_hyperlinks(empty, &format!(r#" xmlns:x="{NS_MAIN}""#)).unwrap();
        assert_eq!(splice_links(empty, &el, &[], n, &wrapped).unwrap(), wrapped);
    }

    /// Links inside the rectangle, in order; a crossing one refuses with
    /// its range; one whose range does not parse is left.
    #[test]
    fn links_inside_rectangle() {
        let xml = r#"<hyperlinks><hyperlink ref="A1"/><hyperlink ref="B2:C3"/><hyperlink ref="bad"/><hyperlink ref="E5"/></hyperlinks>"#;
        let links = xlsx_sheet::read_hyperlinks(xml, "").unwrap().links;
        assert_eq!(links_inside(&links, "S", 1, 1, 3, 3).unwrap(), [0, 1]);
        assert!(links_inside(&links, "S", 6, 6, 9, 9).unwrap().is_empty());
        let err = links_inside(&links, "S", 3, 3, 5, 5).unwrap_err();
        let r = err.downcast_ref::<Rejection>().unwrap();
        assert_eq!(
            (r.code.as_str(), r.field.as_str(), r.detail.as_str()),
            (cli::CODE_OPERATION_FAILED, "at", "S!B2:C3")
        );
    }
}
