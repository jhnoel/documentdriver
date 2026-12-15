package ops_test

import (
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestCellMergeIdentity: cell.merge of a merge the sheet already has
// (read's own value) is a no-op, as every other value read shows is
// (hunt 6 #9: it was refused as overlapping); a different range over
// it is still refused.
func TestCellMergeIdentity(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := book(`<row r="2"><c r="H2"><v>1</v></c></row>`)
		b.Sheets[0].Tail = `<mergeCells count="1"><mergeCell ref="H2:I3"/></mergeCells>`
		r := runOps(t, b, &ops.CellMerge{At: ops.AtRange("Budget!H2:I3")}).ok()
		if len(r.ws.Touched()) != 0 || len(r.env[0].Changed) != 0 {
			t.Errorf("identity merge wrote %v, changed %v", r.ws.Touched(), r.env[0].Changed)
		}
		runOps(t, b, &ops.CellMerge{At: ops.AtRange("Budget!H2:J3")}).refused(0, "operation_failed", "at")
	})
}
