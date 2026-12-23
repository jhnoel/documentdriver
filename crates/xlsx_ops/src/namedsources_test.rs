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

/// A consolidation's range set names its sheet or its table as a worksheet
/// source does; one with a relationship is in another workbook.
#[test]
fn pivot_range_sets() {
    for (attrs, rename, remove) in [
        (r#"ref="A1:B9" sheet="budget""#, true, true),
        (r#"ref="A1:B9" sheet="Other""#, false, false),
        (r#"name="sales""#, false, true),
        (r#"ref="A1:B9" sheet="Budget" r:id="rId1""#, false, false),
    ] {
        let pivot = format!(
            r#"<pivotCacheDefinition{REL_DECL}><cacheSource type="consolidation"><consolidation><rangeSets><rangeSet {attrs}/></rangeSets></consolidation></cacheSource></pivotCacheDefinition>"#
        );
        let parts = RenameParts {
            pivot_caches: vec![pivot.clone()],
            ..Default::default()
        };
        assert_eq!(rename_guard(&parts, "Budget").is_err(), rename, "{attrs}");
        let parts = DeleteParts {
            pivot_caches: vec![pivot],
            ..Default::default()
        };
        let guard = delete_guard(&parts, "Budget", &["Sales".into()]);
        assert_eq!(guard.is_err(), remove, "{attrs}");
    }
}

/// A chart's filtered series name their sheets in sqref elements.
#[test]
fn chart_filtered_series() {
    let chart = r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart"><c15:ser><c15:formulaRef><c15:sqref>(Other!$A$1,Budget!$A$1)</c15:sqref></c15:formulaRef></c15:ser></c:chartSpace>"#;
    let parts = RenameParts {
        charts: vec![chart.into()],
        ..Default::default()
    };
    assert!(rename_guard(&parts, "Budget").is_err());
    assert!(rename_guard(&parts, "Third").is_ok());
}
