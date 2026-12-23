package edit

import (
	"fmt"
	"reflect"
	"strings"
	"testing"
)

// bandRows is rows 1 to 60 without row 40, some without an r, with cells
// without an r and comments between them.
func bandRows() string {
	var b strings.Builder
	for r := 1; r <= 60; r++ {
		num := ""
		if r%7 != 0 || r == 42 {
			num = fmt.Sprintf(` r="%d"`, r)
		}
		if r == 40 {
			continue
		}
		fmt.Fprintf(&b, `<row%s><c><v>%d</v></c><c t="str"><f>A1</f><v>x&amp;%d</v></c><c r="E%d" s="1"/></row> <!-- %d -->`, num, r, r, r, r)
	}
	return b.String()
}

// TestEachBand: Each over any rows gives the cells that Each over the
// whole sheet gives in them, edits included, whether it reads the band's
// rows alone or the sheet.
func TestEachBand(t *testing.T) {
	s, err := openBook(t, oneSheet(bandRows())).Sheet("S")
	if err != nil {
		t.Fatal(err)
	}
	for _, edit := range []error{s.ClearCell(3, 1), s.SetCell(9, 3, `<c r="C9"><v>9</v></c>`), s.SetCell(40, 2, `<c r="B40"><v>9</v></c>`), s.SetCell(70, 1, `<c r="A70"><v>9</v></c>`)} {
		if edit != nil {
			t.Fatal(edit)
		}
	}
	each := func(r1, c1, r2, c2 int) []Cell {
		var out []Cell
		if err := s.Each(r1, c1, r2, c2, func(c Cell) error { out = append(out, c); return nil }); err != nil {
			t.Fatal(err)
		}
		return out
	}
	all := each(1, 1, 100, 20)
	if len(all) != 59*3+2 {
		t.Fatalf("%d cells", len(all))
	}
	alone := 0
	for r1 := 1; r1 <= 72; r1++ {
		for _, n := range []int{0, 1, 5} {
			for _, cols := range [][2]int{{1, 20}, {2, 3}} {
				var want []Cell
				for _, c := range all {
					if c.Row >= r1 && c.Row <= r1+n && c.Col >= cols[0] && c.Col <= cols[1] {
						want = append(want, c)
					}
				}
				if got := each(r1, cols[0], r1+n, cols[1]); !reflect.DeepEqual(got, want) {
					t.Fatalf("rows %d to %d, columns %v: %+v, want %+v", r1, r1+n, cols, got, want)
				}
			}
			if part, ok := s.bandPart(r1, r1+n); ok && part != "" {
				alone++
			}
		}
	}
	if alone < 100 {
		t.Errorf("only %d bands were read alone", alone)
	}
}

// TestEachBandAfterAnEmptySheetData: the rows of a sheet whose first
// sheetData is empty are read from the second, whichever are asked for.
func TestEachBandAfterAnEmptySheetData(t *testing.T) {
	for _, first := range []string{"<sheetData/>", "<sheetData></sheetData>"} {
		b := oneSheet(bandRows())
		b.Sheets[0].Head = first
		s, err := openBook(t, b).Sheet("S")
		if err != nil {
			t.Fatal(err)
		}
		for r := 1; r <= 60; r++ {
			n := 0
			if err := s.Each(r, 1, r, 20, func(c Cell) error { n++; return nil }); err != nil {
				t.Fatal(err)
			}
			if want := 3; r != 40 && n != want {
				t.Errorf("%s: row %d has %d cells, want %d", first, r, n, want)
			}
		}
	}
}
