package edit

import (
	"errors"
	"testing"
)

// TestSplitRow: a row with another element between its cells takes the
// edits that have a place, and refuses the others, naming the operation
// that first edited the row.
func TestSplitRow(t *testing.T) {
	const g, h = `<c r="G2"><v>7</v></c>`, `<c r="H2"><v>8</v></c>`
	do := func(t *testing.T, err error) {
		t.Helper()
		if err != nil {
			t.Fatal(err)
		}
	}
	split := func(t *testing.T) *Sheet {
		w := openBook(t, oneSheet(`<row r="1"><c r="A1"/></row><row r="2"><c r="A2"/><v>1</v><c r="G2"/></row>`))
		s, err := w.Sheet("S")
		do(t, err)
		return s
	}
	refused := func(t *testing.T, s *Sheet, op int) {
		t.Helper()
		err := s.w.Flush()
		var u *Unreadable
		if !errors.As(err, &u) || u.Detail != "row 2: a cell follows content that is not a cell" {
			t.Fatalf("flush: %v", err)
		}
		if got, ok := s.w.AtFault(); !ok || got != op {
			t.Errorf("at fault: %d, %v; want %d", got, ok, op)
		}
	}
	t.Run("cells in place", func(t *testing.T) {
		s := split(t)
		do(t, s.SetCell(2, 7, g))
		do(t, s.SetCell(2, 1, `<c r="A2"><v>6</v></c>`))
		want := `<sheetData><row r="1"><c r="A1"/></row><row r="2"><c r="A2"><v>6</v></c><v>1</v><c r="G2"><v>7</v></c></row></sheetData>`
		if got := sheetData(t, flushed(t, s)); got != want {
			t.Errorf("got  %s\nwant %s", got, want)
		}
	})
	t.Run("a new last cell beside another edit", func(t *testing.T) {
		s := split(t)
		do(t, s.SetCell(1, 1, `<c r="A1"><v>1</v></c>`))
		s.w.SetOp(3)
		do(t, s.SetCell(2, 7, g))
		s.w.SetOp(4)
		do(t, s.SetCell(2, 8, h))
		refused(t, s, 3)
	})
	t.Run("an edit taken back", func(t *testing.T) {
		s := split(t)
		do(t, s.SetCell(2, 7, g))
		do(t, s.SetCell(2, 8, h))
		do(t, s.SetCell(2, 8, ""))
		flushed(t, s)
	})
	t.Run("row attributes", func(t *testing.T) {
		s := split(t)
		s.w.SetOp(2)
		if _, _, err := s.RowAttrs(2); err != nil {
			t.Fatal(err)
		}
		do(t, s.SetRowAttrs(2, AttrEdit{Name: "ht", Value: "30"}))
		refused(t, s, 2)
	})
}
