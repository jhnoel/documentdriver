package read

import (
	"fmt"
	"testing"

	"github.com/jhnoel/documentdriver/internal/laws"
)

// TestUnitListCost: the unit lists a sheet read builds for --limit
// (ruling B53) cost a bounded amount per unit over the cells' cost: a
// merge and a validation per row of 4,000 rows, read whole, against the
// same rows without them. The bound catches a list that is copied again
// per entry: an entry boxed to be sized, a geometry or row-load slice
// regrown, a one-area slice per merge. Measured when it was set: 3,519 bytes and
// 30.4 allocations per row (4,424 and 33.4 with those copies; 2,944 and
// 26.3 before the lists were counted for --limit). Under -race, which adds
// allocations, it is logged only.
func TestUnitListCost(t *testing.T) {
	const n, maxBytes, maxAllocs = 4000, 3650, 31
	merges, sqrefs := make([]string, n), make([]string, n)
	for r := 1; r <= n; r++ {
		merges[r-1], sqrefs[r-1] = fmt.Sprintf("B%d:C%d", r, r), fmt.Sprintf("D%d", r)
	}
	plain := unitBook(t, n, "")
	units := unitBook(t, n, mergeTail(merges...)+validationTail(sqrefs...))
	cost := func(input []byte) laws.Cost {
		c, err := laws.Measure(1, func() error {
			_, err := Cells(input, CellsRequest{Sheet: "sheet:S", Limit: 0}, Options{})
			return err
		})
		if err != nil {
			t.Fatal(err)
		}
		return c
	}
	p, u := cost(plain), cost(units)
	bytes, allocs := float64(u.Bytes-p.Bytes)/n, float64(u.Mallocs-p.Mallocs)/n
	t.Logf("per row with a merge and a validation: %.0f bytes, %.1f allocations", bytes, allocs)
	if bytes > maxBytes || allocs > maxAllocs {
		if laws.RaceEnabled {
			t.Skip("the race detector adds allocations: the bound is checked without it")
		}
		t.Errorf("unit lists cost %.0f bytes and %.1f allocations per row, want at most %d and %d", bytes, allocs, maxBytes, maxAllocs)
	}
}
