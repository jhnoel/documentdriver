package apply

import (
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// hazardsOn returns the hazards of kind kind whose id is id.
func hazardsOn(hazards []plan.Hazard, kind, id string) []plan.Hazard {
	var out []plan.Hazard
	for _, h := range hazards {
		if h.Kind == kind && h.ID == id {
			out = append(out, h)
		}
	}
	return out
}

// TestCopyHazardsNew (ruling C21; C12 for the ids): a hazard means the
// same in every case: new when the output has an occurrence the input
// lacked. A copy's carried findings are new on the copy's address and
// name the input sheet; the source's own findings, on a source the plan
// also edits, are on the source's address, not new, and name nothing; a
// fault another op gives a clean copy is new without a source; a
// finding in a part that is no worksheet keeps the part name.
func TestCopyHazardsNew(t *testing.T) {
	xlsxtest.Skip(t, func() {
		t.Run("the source's own findings are not new", func(t *testing.T) {
			res, _ := runPlan(t, writeBook(t, defectBook()),
				&ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Budget")), Name: "Copy"},
				&ops.CellSet{At: ops.AtCell("Budget!B1"), Value: ops.Num(2)})
			for _, kind := range []string{"worksheet.empty-container", "worksheet.style-range"} {
				wantCarried(t, res.Hazards, kind, "Copy")
				own := hazardsOn(res.Hazards, kind, model.SheetID("Budget"))
				if len(own) != 1 || own[0].New || strings.Contains(own[0].Detail, "copied from") {
					t.Errorf("%s on sheet:Budget: %+v, want one, not new, naming no source", kind, own)
				}
			}
			for _, h := range res.Hazards {
				if strings.HasPrefix(h.ID, "xl/") {
					t.Errorf("a worksheet finding reported by part name: %+v", h)
				}
			}
		})
		t.Run("a fault a later op gives a clean copy names no source", func(t *testing.T) {
			b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
				{Name: "Budget", Rows: `<row r="1"><c r="A1"><v>1</v></c><c r="B1"><f>Third!A1</f></c></row>`},
				{Name: "Third", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`},
			}}
			res, _ := runPlan(t, writeBook(t, b),
				&ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Budget")), Name: "Copy"},
				&ops.SheetDelete{At: ops.AtSheet(model.SheetID("Third"))})
			got := hazardsOn(res.Hazards, "ref-error", "Copy!B1")
			if len(got) != 1 || !got[0].New || strings.Contains(got[0].Detail, "copied from") {
				t.Errorf("ref-error on Copy!B1: %+v, want one, new, naming no source (all: %+v)", got, res.Hazards)
			}
		})
		t.Run("a workbook finding keeps the part name", func(t *testing.T) {
			b := defectBook()
			b.DefinedNames = `<definedName name="AB12">Budget!$A$1</definedName>`
			res, _ := runPlan(t, writeBook(t, b),
				&ops.SheetRename{At: ops.AtSheet(model.SheetID("Other")), Name: "Other2"})
			got := hazardsOn(res.Hazards, "name.ref-shaped", "xl/workbook.xml")
			if len(got) != 1 || got[0].New {
				t.Errorf("name.ref-shaped on xl/workbook.xml: %+v, want one, not new (all: %+v)", got, res.Hazards)
			}
		})
	})
}
