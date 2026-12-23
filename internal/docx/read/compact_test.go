package read

import (
	"encoding/json"
	"fmt"
	"reflect"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/docx/model"
)

// TestSelectionPairs checks addresses, order, whitespace and the final
// selection space across all three revision views.
func TestSelectionPairs(t *testing.T) {
	b := docOnly(t, `<w:p w14:paraId="0000000A"><w:r><w:t>α</w:t><w:tab/></w:r></w:p><w:p w14:paraId="0000000B"><w:r><w:br/></w:r></w:p>`)
	for _, v := range []string{"markup", "final", "original"} {
		got, err := Read(b, "document", v, Options{})
		if err != nil {
			t.Fatal(err)
		}
		pairs := got.Value["selections"].(Object)["paragraphs"].([]any)
		if len(pairs) != 2 {
			t.Fatal(pairs)
		}
		if !reflect.DeepEqual(pairs, []any{[]any{"0000000A", "α\t"}, []any{"0000000B", "\n"}}) {
			t.Fatal(pairs)
		}
	}
}

// TestShareCellProperties checks interning without merging different cells.
func TestShareCellProperties(t *testing.T) {
	var cells []any
	for i := range 6 {
		cells = append(cells, Object{"grid_column": i + 1, "properties": Object{"tcW": Object{"w": "1200", "type": "dxa"}, "shd": Object{}}})
	}
	cells = append(cells, Object{"grid_column": 7, "properties": Object{"tcW": Object{"w": "1201"}}})
	value := Object{"tables": []any{Object{"rows": []any{Object{"cells": cells}}}}}
	if err := shareCellProperties(value); err != nil {
		t.Fatal(err)
	}
	if len(value["cell_properties"].([]any)) != 1 || cells[5].(Object)["properties"] != int64(0) || cells[6].(Object)["properties"] == int64(0) {
		t.Fatal(value)
	}
}

// TestBoundaryAnchors checks independent ranges beginning or ending outside
// paragraphs at both body and table-cell boundaries.
func TestBoundaryAnchors(t *testing.T) {
	b := docOnly(t, `<w:commentRangeStart w:id="1"/><w:p><w:r><w:t>A</w:t></w:r></w:p><w:tbl><w:tr><w:tc><w:p><w:commentRangeStart w:id="2"/><w:r><w:t>B</w:t></w:r></w:p><w:commentRangeEnd w:id="1"/></w:tc></w:tr></w:tbl><w:p><w:r><w:t>C</w:t></w:r></w:p><w:commentRangeEnd w:id="2"/><w:p><w:r><w:t>D</w:t></w:r></w:p>`)
	d, err := model.OpenDocument(b)
	if err != nil {
		t.Fatal(err)
	}
	got := documentCommentAnchors(d)
	for id, want := range map[string]string{"1": "AB", "2": "BC"} {
		var text string
		for _, r := range got[id] {
			text += r["select"].(string)
		}
		if text != want || len(got[id]) != 2 {
			t.Fatalf("%s: %v", id, got)
		}
	}
}

// TestAnchorLimits checks that overlapping ranges are listed up to a
// number and an amount of text, with one note.
func TestAnchorLimits(t *testing.T) {
	for _, c := range []struct {
		comments, paragraphs int
		text                 string
		want                 int
	}{
		{400, 250, "x", maxAnchorRanges},
		{400, 260, "x", maxAnchorRanges},
		{16, 3, strings.Repeat("y", 1<<20), 16},
	} {
		var marks strings.Builder
		for i := range c.comments {
			fmt.Fprintf(&marks, `<w:commentRangeStart w:id="%d"/>`, i)
		}
		d, err := model.OpenDocument(docOnly(t, marks.String()+strings.Repeat(`<w:p><w:r><w:t>`+c.text+`</w:t></w:r></w:p>`, c.paragraphs)))
		if err != nil {
			t.Fatal(err)
		}
		before, got := len(d.Pkg.Notes()), 0
		for _, r := range documentCommentAnchors(d) {
			got += len(r)
		}
		more := 0
		if c.comments*c.paragraphs > c.want {
			more = 1
		}
		if n := len(d.Pkg.Notes()) - before; got != c.want || n != more {
			t.Errorf("%d comments over %d paragraphs: %d ranges and %d notes, want %d and %d", c.comments, c.paragraphs, got, n, c.want, more)
		}
	}
}

// TestSectionInventory checks a wrapped break and the empty final section.
func TestSectionInventory(t *testing.T) {
	b := docOnly(t, `<w:sdt><w:sdtContent><w:p w14:paraId="0000000A"><w:pPr><w:sectPr><w:pgSz w:w="12345"/><w:titlePg/></w:sectPr></w:pPr></w:p></w:sdtContent></w:sdt><w:sectPr/>`)
	r, err := Read(b, "document", "", Options{})
	if err != nil {
		t.Fatal(err)
	}
	h := r.Value["markup"].(string)
	sections := r.Value["sections"].([]any)
	if len(sections) != 2 || strings.Count(h, "<section ") != 2 || !strings.Contains(h, "data-first-page") || strings.Contains(h, "data-page-width") || sections[0].(Object)["page_size"].(Object)["w"] != json.Number("617.25") || sections[0].(Object)["id"] != "section:0000000A" {
		t.Fatal(r.Value)
	}
}

// TestRowLayoutReferences checks that identical rows point to the first
// occurrence in their own table and that a different span stays explicit.
func TestRowLayoutReferences(t *testing.T) {
	row := func(span int) Object { return Object{"cells": []any{Object{"grid_column": 1, "grid_span": span}}} }
	tables := []any{Object{"rows": []any{row(2), row(3), row(2), row(2)}}, Object{"rows": []any{row(2), row(2)}}}
	if err := shareCellProperties(Object{"tables": tables}); err != nil {
		t.Fatal(err)
	}
	for _, item := range tables {
		rows := item.(Object)["rows"].([]any)
		for i, r := range rows {
			if i == 0 || i == 1 && len(rows) == 4 {
				if r.(Object)["cells"] == nil {
					t.Fatal(rows)
				}
			} else if !reflect.DeepEqual(r, Object{"same_as_row": 1}) {
				t.Fatal(rows)
			}
		}
	}
}
