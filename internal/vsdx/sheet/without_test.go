package sheet

import (
	"strconv"
	"strings"
	"testing"
)

// TestWithout checks that Without hides exactly the one cell, on a
// sheet below and above mapThreshold cells, leaves s itself as it was,
// and returns s for a key it does not store.
func TestWithout(t *testing.T) {
	for _, n := range []int{3, mapThreshold + 5} {
		t.Run(strconv.Itoa(n), func(t *testing.T) {
			var b strings.Builder
			b.WriteString("<Shape ID='1'>")
			for i := range n {
				b.WriteString("<Cell N='C" + strconv.Itoa(i) + "' V='" + strconv.Itoa(i) + "'/>")
			}
			b.WriteString("<Section N='Geometry' IX='0'><Row T='MoveTo' IX='1'><Cell N='X' V='7'/></Row></Section></Shape>")
			s, _ := indexXML(t, b.String())
			gone := ShapeCell("C1")
			w := s.Without(gone)
			if _, ok := w.Cell(gone); ok {
				t.Error("Without(C1) still stores C1")
			}
			if c, ok := s.Cell(gone); !ok || c.V != "1" {
				t.Errorf("s lost C1: %+v %v", c, ok)
			}
			for i := range n {
				if i == 1 {
					continue
				}
				if c, ok := w.Cell(ShapeCell("C" + strconv.Itoa(i))); !ok || c.V != strconv.Itoa(i) {
					t.Errorf("C%d = %+v %v, want V %d", i, c, ok, i)
				}
			}
			if c, ok := w.Cell(IndexedRowCell("Geometry", 0, 1, "X")); !ok || c.V != "7" {
				t.Errorf("Geometry X = %+v %v, want V 7", c, ok)
			}
			if len(w.Rows("Geometry")) != 1 {
				t.Errorf("rows %v, want the Geometry row", w.Rows("Geometry"))
			}
			if s.Without(ShapeCell("Absent")) != s {
				t.Error("Without of an absent key is not s")
			}
		})
	}
}
