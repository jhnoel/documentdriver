package shift

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/edit"
)

// TestPutBackColsNoRuns: columns held for a cols element without col
// elements come back as the sheet's only ones.
func TestPutBackColsNoRuns(t *testing.T) {
	back := []edit.HeldCol{{Min: 16384, Max: 16384, XML: `<col min="16385" max="16385" width="9"/>`, Tail: true}}
	for _, cols := range []string{"", "<cols/>", "<cols></cols>"} {
		got, err := putBackCols(cols, back, [2]string{"<cols>", "</cols>"})
		if want := `<cols><col min="16384" max="16384" width="9"/></cols>`; err != nil || got != want {
			t.Errorf("%q: got %s, %v; want %s", cols, got, err, want)
		}
	}
}
