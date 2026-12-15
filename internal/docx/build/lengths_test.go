package build

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// TestPlaceTableLengths: a table from html (create, a note's table)
// writes its widths, cell spacing, margins, row heights and grid in the
// form of its part's conformance class: Transitional twips and
// fiftieths, Strict universal measures in points and percentages, with
// Strict's start for a left margin; NewTable's grid likewise.
func TestPlaceTableLengths(t *testing.T) {
	src := `<table style="width:50%;border-collapse:separate;border-spacing:1pt;padding-left:5.4pt;">` +
		`<tr style="height:20pt;"><td style="width:72pt;padding-right:4pt;">a</td><td>b</td></tr></table>`
	for _, c := range []struct {
		class string
		doc   string
		want  []string
	}{
		{"transitional", doc, []string{
			`<w:tblW w:w="2500" w:type="pct"/>`, `<w:tblCellSpacing w:w="20" w:type="dxa"/>`, `<w:tblCellMar><w:left w:w="108" w:type="dxa"/></w:tblCellMar>`,
			`<w:tblGrid><w:gridCol w:w="2400"/><w:gridCol w:w="2400"/></w:tblGrid>`, `<w:trHeight w:val="400"/>`,
			`<w:tcW w:w="1440" w:type="dxa"/>`, `<w:tcMar><w:right w:w="80" w:type="dxa"/></w:tcMar>`,
		}},
		{"strict", strings.ReplaceAll(doc, model.NSW, model.NSStrictW), []string{
			`<w:tblW w:w="50%" w:type="pct"/>`, `<w:tblCellSpacing w:w="1pt" w:type="dxa"/>`, `<w:tblCellMar><w:start w:w="5.40pt" w:type="dxa"/></w:tblCellMar>`,
			`<w:tblGrid><w:gridCol w:w="120pt"/><w:gridCol w:w="120pt"/></w:tblGrid>`, `<w:trHeight w:val="20pt"/>`,
			`<w:tcW w:w="72pt" w:type="dxa"/>`, `<w:tcMar><w:end w:w="4pt" w:type="dxa"/></w:tcMar>`,
		}},
	} {
		h, p, _ := fixtureOf(t, c.doc)
		tbl, err := PlaceTable(h, p.Parent(), p, blocksOf(t, src)[0].Table, placeAll)
		if err != nil {
			t.Fatal(err)
		}
		got := string(tbl.Bytes())
		for _, w := range c.want {
			if !strings.Contains(got, w) {
				t.Errorf("%s: no %s in\n%s", c.class, w, got)
			}
		}
		n, _, err := NewTable(h, p.Parent(), 1, 2)
		if err != nil {
			t.Fatal(err)
		}
		if got, w := string(n.Bytes()), c.want[3]; !strings.Contains(got, w) {
			t.Errorf("%s: NewTable wrote %s, want %s in it", c.class, got, w)
		}
	}
}
