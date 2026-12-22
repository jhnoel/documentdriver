package ops

import "testing"

const relDecl = ` xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships" xmlns:s="http://purl.oclc.org/ooxml/officeDocument/relationships"`

// TestRenameElementLinks: a rename rewrites the location of a link
// inside the workbook only; with a relationship, the location is a place
// in the relationship's target.
func TestRenameElementLinks(t *testing.T) {
	const (
		open  = `<w` + relDecl + `>`
		links = `<hyperlinks><hyperlink ref="A1" r:id="rId1" location="Budget!A1"/><hyperlink ref="A2" location="Budget!A1"/><hyperlink ref="A3" s:id="rId2" location="Budget!A1"/><hyperlink ref="A4" r:id="" location="Budget!A1"/></hyperlinks>`
		want  = `<hyperlinks><hyperlink ref="A1" r:id="rId1" location="Budget!A1"/><hyperlink ref="A2" location="Plan!A1"/><hyperlink ref="A3" s:id="rId2" location="Budget!A1"/><hyperlink ref="A4" r:id="" location="Plan!A1"/></hyperlinks>`
	)
	got, n, err := RenameElement("hyperlinks", open+links+`</w>`, "Budget", "Plan")
	if err != nil || n != 2 || got != open+want+`</w>` {
		t.Errorf("RenameElement = %s, %d, %v", got, n, err)
	}
	if r := renamedLinks(links, relDecl, "Budget", "Plan"); r.unparsed || len(r.areas) != 2 || r.areas[0].From.Row != 2 || r.areas[1].From.Row != 4 {
		t.Errorf("renamedLinks = %+v", r)
	}
}

// TestPivotRangeSets: a consolidation's range set names its sheet or its
// table as a worksheet source does; one with a relationship is in
// another workbook.
func TestPivotRangeSets(t *testing.T) {
	pivot := func(attrs string) []string {
		return []string{`<pivotCacheDefinition` + relDecl + `><cacheSource type="consolidation"><consolidation><rangeSets><rangeSet ` + attrs + `/></rangeSets></consolidation></cacheSource></pivotCacheDefinition>`}
	}
	for _, c := range []struct {
		attrs          string
		rename, remove bool
	}{
		{`ref="A1:B9" sheet="budget"`, true, true},
		{`ref="A1:B9" sheet="Other"`, false, false},
		{`name="sales"`, false, true},
		{`ref="A1:B9" sheet="Budget" r:id="rId1"`, false, false},
	} {
		if err := RenameGuard(RenameParts{PivotCaches: pivot(c.attrs)}, "Budget"); (err != nil) != c.rename {
			t.Errorf("RenameGuard(%s): %v", c.attrs, err)
		}
		if err := DeleteGuard(DeleteParts{PivotCaches: pivot(c.attrs)}, "Budget", []string{"Sales"}); (err != nil) != c.remove {
			t.Errorf("DeleteGuard(%s): %v", c.attrs, err)
		}
	}
}

// TestChartFilteredSeries: a chart's filtered series name their sheets
// in sqref elements.
func TestChartFilteredSeries(t *testing.T) {
	chart := RenameParts{Charts: []string{`<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:c15="http://schemas.microsoft.com/office/drawing/2012/chart"><c15:ser><c15:formulaRef><c15:sqref>(Other!$A$1,Budget!$A$1)</c15:sqref></c15:formulaRef></c15:ser></c:chartSpace>`}}
	if RenameGuard(chart, "Budget") == nil {
		t.Error("a filtered series on the sheet is not seen")
	}
	if err := RenameGuard(chart, "Third"); err != nil {
		t.Error(err)
	}
}
