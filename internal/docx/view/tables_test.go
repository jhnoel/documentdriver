package view

import (
	"fmt"
	"testing"
)

// TestGridColumnCountsGridBefore checks that a cell's grid column counts
// the columns its row skips (w:gridBefore) and the spans before it, as
// the table operations' column addresses do.
func TestGridColumnCountsGridBefore(t *testing.T) {
	cell := func(span string) string {
		if span == "" {
			return `<w:tc><w:p/></w:tc>`
		}
		return `<w:tc><w:tcPr><w:gridSpan w:val="` + span + `"/></w:tcPr><w:p/></w:tc>`
	}
	body := `<w:tbl><w:tblGrid><w:gridCol/><w:gridCol/><w:gridCol/><w:gridCol/><w:gridCol/></w:tblGrid>` +
		`<w:tr><w:trPr><w:gridBefore w:val="2"/></w:trPr>` + cell("2") + cell("") + `</w:tr>` +
		`<w:tr>` + cell("") + cell("") + `</w:tr>` +
		`<w:tr><w:trPr><w:gridBefore w:val="x"/></w:trPr>` + cell("") + `</w:tr></w:tbl>`
	d := build(t, map[string]string{"word/document.xml": docHead + body + `<w:sectPr/></w:body></w:document>`})
	tables := TableInventory(d.XML)
	rows := tables[0].(map[string]any)["rows"].([]any)
	var got []string
	for _, r := range rows {
		for _, c := range r.(map[string]any)["cells"].([]any) {
			got = append(got, fmt.Sprint(c.(map[string]any)["grid_column"]))
		}
	}
	if want := "[3 5 1 2 1]"; fmt.Sprint(got) != want {
		t.Errorf("grid columns %v, want %s", got, want)
	}
}

// TestTablePropertiesNested (hunt 4, finding 10): the inventory's table,
// row and cell properties leave out the whitespace between the elements
// of pretty-printed XML (no "" property) and show a property's child
// elements by local name with their attributes (borders, margins), not
// an empty object.
func TestTablePropertiesNested(t *testing.T) {
	body := "<w:tbl>\n  <w:tblPr>\n    <w:tblW w:w=\"5000\" w:type=\"pct\"/>\n    <w:tblBorders>\n" +
		"      <w:top w:val=\"single\" w:sz=\"4\"/>\n      <w:insideH w:val=\"nil\"/>\n    </w:tblBorders>\n" +
		"    <w:tblCellMar>\n      <w:left w:w=\"108\" w:type=\"dxa\"/>\n    </w:tblCellMar>\n  </w:tblPr>\n" +
		"  <w:tblGrid><w:gridCol w:w=\"100\"/></w:tblGrid>\n" +
		"  <w:tr>\n    <w:trPr>\n      <w:tblHeader/>\n    </w:trPr>\n    <w:tc>\n      <w:tcPr>\n" +
		"        <w:tcBorders>\n          <w:bottom w:val=\"double\"/>\n        </w:tcBorders>\n" +
		"        <w:tcMar>\n          <w:top w:w=\"0\" w:type=\"dxa\"/>\n        </w:tcMar>\n      </w:tcPr>\n" +
		"      <w:p/>\n    </w:tc>\n  </w:tr>\n</w:tbl>"
	d := build(t, map[string]string{"word/document.xml": docHead + body + `<w:sectPr/></w:body></w:document>`})
	table := AgentTableInventory(d.XML)[0].(map[string]any)
	row := table["rows"].([]any)[0].(map[string]any)
	cell := row["cells"].([]any)[0].(map[string]any)
	for _, c := range []struct {
		name string
		got  any
		want string
	}{
		{"table", table["properties"], "map[tblBorders:map[insideH:map[val:nil] top:map[sz:4 val:single]] tblCellMar:map[left:map[type:dxa w:108]] tblW:map[type:pct w:5000]]"},
		{"row", row["properties"], "map[tblHeader:map[]]"},
		{"cell", cell["properties"], "map[tcBorders:map[bottom:map[val:double]] tcMar:map[top:map[type:dxa w:0]]]"},
	} {
		if got := fmt.Sprint(c.got); got != c.want {
			t.Errorf("%s properties %s, want %s", c.name, got, c.want)
		}
	}
}
