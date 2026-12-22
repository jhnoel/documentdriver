package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// TestNewCellStyle: a new cell takes the style of its row or column when
// cellXfs has it, else style 0.
func TestNewCellStyle(t *testing.T) {
	for _, tc := range []struct{ row, col, want string }{
		{` s="1" customFormat="1"`, "", `<c r="A1" s="1"><v>5</v></c>`},
		{` s="-3" customFormat="1"`, "", `<c r="A1"><v>5</v></c>`},
		{` s="77" customFormat="1"`, "", `<c r="A1"><v>5</v></c>`},
		{"", "1", `<c r="A1" s="1"><v>5</v></c>`},
		{"", "-1", `<c r="A1"><v>5</v></c>`},
		{"", "77", `<c r="A1"><v>5</v></c>`},
	} {
		b := book(`<row r="1"` + tc.row + `/>`)
		b.XFs = []int{0, 14}
		if tc.col != "" {
			b.Sheets[0].Head = `<cols><col min="1" max="1" width="9" style="` + tc.col + `"/></cols>`
		}
		r := runOps(t, b, &ops.CellSet{At: ops.AtCell("Budget!A1"), Value: ops.Num(5)}).ok()
		if x := r.sheet(1); !strings.Contains(x, tc.want) {
			t.Errorf("row%s, column %q: %s", tc.row, tc.col, x)
		}
	}
}
