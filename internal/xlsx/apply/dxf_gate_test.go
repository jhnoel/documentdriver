package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/integrity"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestCondFormatDanglingDxfInput (contract section 10): a conditional
// format rule whose dxfId names no dxfs entry is a defect the input
// already had, so the commit gate (integrity.WorksheetDxf) never
// refuses an edit of its sheet for it. On cfBook with Budget's G1:G5
// rule naming dxfId 7 (the list has 3; 7 is past the index a plan
// appends at, so no made entry gives it a format): a set with a new
// dxf, a set with a dxf the list holds, a delete of another
// conditional format and a cell.set on the sheet all apply, and the
// output keeps the dangling rule, its read still without a format.
func TestCondFormatDanglingDxfInput(t *testing.T) {
	xlsxtest.Skip(t, func() {
		book := cfBook()
		book.Sheets[0].Tail = strings.Replace(book.Sheets[0].Tail, `<cfRule type="duplicateValues" dxfId="0"`, `<cfRule type="duplicateValues" dxfId="7"`, 1)
		in, _ := hlWrite(t, book)
		dangling := integrity.Finding{Kind: integrity.WorksheetDxf, Part: "/xl/worksheets/sheet1.xml", Key: "7"}
		for label, spec := range map[string]ops.Spec{
			"set, new dxf":      setCF("Budget!J1:J5", madeDxfA),
			"set, held dxf":     setCF("Budget!J1:J5", &ops.CondDxf{Color: ops.Ptr("9C0006"), Fill: ops.Ptr("FFC7CE")}),
			"delete another":    deleteCF("Budget!B2:B10"),
			"cell.set on sheet": &ops.CellSet{At: ops.AtCell("Budget!A2"), Value: ops.Num(1)},
		} {
			res, data := runPlan(t, in, spec)
			if res.Saved == "" {
				t.Errorf("%s: nothing saved", label)
				continue
			}
			if n := integrity.Check(data).Count(dangling); n != 1 {
				t.Errorf("%s: the output has %d rules naming dxfId 7, want the input's 1", label, n)
			}
			if got := condFormatsOf(t, data, "Budget!G1:G5"); strings.Contains(got, `"dxf"`) {
				t.Errorf("%s: the dangling rule reads %s, want no dxf", label, got)
			}
		}
	})
}
