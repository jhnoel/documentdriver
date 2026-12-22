package edit

import (
	"strings"
	"testing"
)

// TestClearKeepsImpliedPlaces: clearing cells of a row whose cells carry
// no r leaves every other cell in its own column, and takes no place for
// a cell that nothing after it depends on.
func TestClearKeepsImpliedPlaces(t *testing.T) {
	const row = `<row r="1"><c><v>1</v></c><c><v>2</v></c><c><v>3</v></c><c r="F1"><v>6</v></c></row>`
	for _, tc := range []struct {
		name  string
		clear []int
		style int // the column SetCellStyle also edits (0: none)
		want  string
	}{
		{"first", []int{1}, 0, `<c r="A1"/><c><v>2</v></c><c><v>3</v></c><c r="F1"><v>6</v></c>`},
		{"two", []int{1, 2}, 0, `<c r="B1"/><c><v>3</v></c><c r="F1"><v>6</v></c>`},
		{"before an r", []int{3}, 0, `<c><v>1</v></c><c><v>2</v></c><c r="F1"><v>6</v></c>`},
		{"all", []int{1, 2, 3, 6}, 0, ``},
		{"next edited", []int{1}, 2, `<c r="A1"/><c s="1"><v>2</v></c><c><v>3</v></c><c r="F1"><v>6</v></c>`},
	} {
		s, err := openBook(t, oneSheet(row)).Sheet("S")
		if err != nil {
			t.Fatal(err)
		}
		for _, c := range tc.clear {
			if err := s.ClearCell(1, c); err != nil {
				t.Fatal(err)
			}
		}
		if tc.style > 0 {
			if err := s.SetCellStyle(1, tc.style, 1); err != nil {
				t.Fatal(err)
			}
		}
		if got := sheetData(t, flushed(t, s)); !strings.Contains(got, `<row r="1">`+tc.want+`</row>`) {
			t.Errorf("%s: %s", tc.name, got)
		}
	}
}

// TestClearKeepsImpliedPlacesInEditedRow: the same holds when the row's
// own attributes change and the row is written whole.
func TestClearKeepsImpliedPlacesInEditedRow(t *testing.T) {
	s, err := openBook(t, oneSheet(`<row r="1"><c r="A1"><v>1</v></c><c><v>2</v></c></row>`)).Sheet("S")
	if err != nil {
		t.Fatal(err)
	}
	if err := s.ClearCell(1, 1); err != nil {
		t.Fatal(err)
	}
	if err := s.SetRowAttrs(1, AttrEdit{Name: "ht", Value: "20"}); err != nil {
		t.Fatal(err)
	}
	if got := sheetData(t, flushed(t, s)); !strings.Contains(got, `<row r="1" ht="20"><c r="A1"/><c><v>2</v></c></row>`) {
		t.Error(got)
	}
}
