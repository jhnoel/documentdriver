package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestE2ESheetDeleteDropsHazards: a ref-error an earlier op reported on
// a sheet the plan then deletes is not in the result (it would name a
// cell that no longer exists); one on a sheet that stays is.
func TestE2ESheetDeleteDropsHazards(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Gone", Rows: `<row r="1"><c r="A1"><f>A5*2</f><v>0</v></c></row><row r="5"><c r="A5"><v>1</v></c></row>`},
			{Name: "Keep", Rows: `<row r="1"><c r="A1"><f>A5*2</f><v>0</v></c></row><row r="5"><c r="A5"><v>1</v></c></row>`},
		}}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		res, err := Run(in, ops.NewPlan(
			&ops.RowDelete{At: ops.AtRows("Gone!5:5")},
			&ops.RowDelete{At: ops.AtRows("Keep!5:5")},
			&ops.SheetDelete{At: ops.AtSheet("sheet:Gone")},
		), Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
		if err != nil {
			t.Fatal(err)
		}
		var refs []string
		for _, h := range res.Hazards {
			if h.Kind == "ref-error" {
				refs = append(refs, h.ID)
			}
		}
		if got := strings.Join(refs, " "); got != "Keep!A1" {
			t.Errorf("ref-error hazards %q, want Keep!A1 only", got)
		}
	})
}
