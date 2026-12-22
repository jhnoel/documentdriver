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
