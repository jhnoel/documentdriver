package apply

import (
	"path/filepath"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestRefErrorHazardsOnce: a cell and a conditional format at the same
// address that both gain #REF! are one ref-error hazard, not the same
// entry twice (hunt 6 #9).
func TestRefErrorHazardsOnce(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{
			Dxfs: []string{`<dxf><font><b/></font></dxf>`},
			Sheets: []xlsxtest.Sheet{
				{Name: "Sum", Rows: `<row r="1"><c r="A1"><f>Gone!A1</f><v>0</v></c></row>`,
					Tail: `<conditionalFormatting sqref="A1"><cfRule type="expression" dxfId="0" priority="1"><formula>Gone!$A$1&gt;0</formula></cfRule></conditionalFormatting>`},
				{Name: "Gone", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			},
		}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		res, err := Run(in, ops.NewPlan(&ops.SheetDelete{At: ops.AtSheet("sheet:Gone")}), Options{Out: filepath.Join(t.TempDir(), "out.xlsx")})
		if err != nil {
			t.Fatal(err)
		}
		var refs []string
		for _, h := range res.Hazards {
			if h.Kind == "ref-error" {
				refs = append(refs, h.ID)
			}
		}
		if got := strings.Join(refs, " "); got != "Sum!A1" {
			t.Errorf("ref-error hazards %q, want Sum!A1 once", got)
		}
	})
}
