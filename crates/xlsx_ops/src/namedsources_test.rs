//! What a rename and a delete see of a sheet's name in links, pivot caches
//! and charts.
use crate::*;

const REL_DECL: &str = r#" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:s="http://purl.oclc.org/ooxml/officeDocument/relationships""#;

/// A rename rewrites the location of a link inside the workbook only; with
/// a relationship, the location is a place in the relationship's target.
#[test]
fn links_with_a_relationship_stay() {
    let links = r#"<hyperlinks><hyperlink ref="A1" r:id="rId1" location="Budget!A1"/><hyperlink ref="A2" location="Budget!A1"/><hyperlink ref="A3" s:id="rId2" location="Budget!A1"/><hyperlink ref="A4" r:id="" location="Budget!A1"/></hyperlinks>"#;
    let want = r#"<hyperlinks><hyperlink ref="A1" r:id="rId1" location="Budget!A1"/><hyperlink ref="A2" location="Plan!A1"/><hyperlink ref="A3" s:id="rId2" location="Budget!A1"/><hyperlink ref="A4" r:id="" location="Plan!A1"/></hyperlinks>"#;
    let wrap = |xml: &str| format!("<w{REL_DECL}>{xml}</w>");
    let src = wrap(links);
    let (got, n) = rename_element("hyperlinks", &src, "Budget", "Plan").unwrap();
    assert_eq!((&*got, n), (wrap(want).as_str(), 2));
    let r = renamed_links(links, REL_DECL, "Budget", "Plan");
    let rows: Vec<i64> = r.areas.iter().map(|a| a.from.row).collect();
    assert_eq!((rows, r.unparsed), (vec![2, 4], false));
}
