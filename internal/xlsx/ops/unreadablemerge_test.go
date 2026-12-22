package ops_test

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
)

// TestUnreadableMergeRef: a mergeCell whose ref does not parse refuses the
// merge operations alone; cells are edited and the element stays.
func TestUnreadableMergeRef(t *testing.T) {
	const merges = `<mergeCells count="2"><mergeCell ref="bogus"/><mergeCell ref="C1:D1"/></mergeCells>`
	b := book(`<row r="1"><c r="A1"><v>1</v></c></row>`)
	b.Sheets[0].Tail = merges
	r := runOps(t, b, &ops.CellSet{At: ops.AtCell("Budget!A1"), Value: ops.Num(2)}).ok()
	if x := r.sheet(1); !strings.Contains(x, `<c r="A1"><v>2</v></c>`) || !strings.Contains(x, merges) {
		t.Error(x)
	}
	runOps(t, b, &ops.CellMerge{At: ops.AtRange("Budget!A3:B3")}).refused(0, cli.CodeUnreadableTarget, "at")
	runOps(t, b, &ops.CellSplit{At: ops.AtRange("Budget!C1:D1")}).refused(0, cli.CodeUnreadableTarget, "at")
}
