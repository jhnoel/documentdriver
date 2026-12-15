package edit

import (
	"strings"
	"testing"
)

// TestOverlayRowOneSpan: several edits in one row (an insert, a
// deletion, a replacement, an insert after the last cell) are written as
// one replacement from the first edit to the end of the last, the bytes
// between them (whitespace, a comment) kept, a new cell placed just
// before the cell after it; pending cells read back
// parsed from their bytes (Cell, Each).
func TestOverlayRowOneSpan(t *testing.T) {
	const row = `<row r="1"><c r="A1"><v>1</v></c> <c r="C1"><v>3</v></c><!-- x --><c r="E1"><v>5</v></c></row>`
	w := openBook(t, oneSheet(row))
	s, err := w.Sheet("S")
	if err != nil {
		t.Fatal(err)
	}
	for _, e := range []struct {
		col int
		xml string
	}{
		{2, `<c r="B1"><v>2</v></c>`},
		{3, ""},
		{5, `<c r="E1"><v>9</v></c>`},
		{6, `<c r="F1" s="0"><v>6</v></c>`},
	} {
		if err := s.SetCell(1, e.col, e.xml); err != nil {
			t.Fatal(err)
		}
	}
	c, err := s.Cell(1, 5)
	if err != nil || !c.Exists || c.Raw.V != "9" || c.XML != `<c r="E1"><v>9</v></c>` {
		t.Fatalf("Cell(1, 5) = %+v, %v", c, err)
	}
	var seen []string
	if err := s.Each(1, 1, 1, 6, func(c Cell) error {
		seen = append(seen, c.Raw.V)
		return nil
	}); err != nil {
		t.Fatal(err)
	}
	if got := strings.Join(seen, ","); got != "1,2,9,6" {
		t.Errorf("Each values: %s", got)
	}
	got := flushed(t, s)
	want := `<sheetData><row r="1"><c r="A1"><v>1</v></c> <c r="B1"><v>2</v></c><!-- x --><c r="E1"><v>9</v></c><c r="F1" s="0"><v>6</v></c></row></sheetData>`
	if sd := sheetData(t, got); sd != want {
		t.Errorf("got  %s\nwant %s", sd, want)
	}
	start := strings.Index(s.orig, "<sheetData")
	end := strings.Index(s.orig, "</sheetData>")
	in := 0
	for _, sp := range s.part.Patch().Spans() {
		if sp.Start >= start && sp.End <= end {
			in++
		}
	}
	if in != 1 {
		t.Errorf("%d spans in sheetData, want 1 for the row", in)
	}
}
