package apply

import (
	"os"
	"path/filepath"
	"slices"
	"testing"

	"github.com/jhnoel/documentdriver/internal/plan"
	"github.com/jhnoel/documentdriver/internal/xlsx/model"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// defectBook is a workbook whose sheet Budget has two defects the
// integrity check finds: an empty mergeCells (the schema requires a
// mergeCell in it) and a cell naming cellXfs entry 5, which does not exist.
func defectBook() xlsxtest.Book {
	return xlsxtest.Book{Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: `<row r="1"><c r="A1" s="5"><v>1</v></c></row>`, Tail: `<mergeCells count="0"/>`},
		{Name: "Other", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`},
	}}
}

// TestSheetDuplicateCarriesDefects: a copy of a sheet holding defects
// the input already had applies (contract §10: a defect the input had
// never blocks the save; the gate stops only what the tool
// introduces), the copy reading as its source, and the copied defects
// are reported as hazards on the copy's part, not new. A copy of the
// copy in the same plan applies too.
func TestSheetDuplicateCarriesDefects(t *testing.T) {
	xlsxtest.Skip(t, func() {
		src := writeBook(t, defectBook())
		data, err := os.ReadFile(src) //nolint:gosec // test file
		if err != nil {
			t.Fatal(err)
		}
		for _, tc := range []struct {
			name   string
			p      *ops.Plan
			copies []string
		}{
			{"one copy", dupPlan("Budget", "Copy", ""), []string{"Copy"}},
			{"a copy of the copy", dupPlan("Budget", "Copy", "",
				&ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Copy")), Name: "Copy2"}), []string{"Copy", "Copy2"}},
		} {
			t.Run(tc.name, func(t *testing.T) {
				out := filepath.Join(t.TempDir(), "out.xlsx")
				r, err := Run(src, tc.p, Options{Out: out})
				if err != nil {
					t.Fatalf("sheet.duplicate of a sheet with the input's own defects: %v", err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				for _, c := range tc.copies {
					if a, b := sheetLook(t, written, c), sheetLook(t, data, "Budget"); a != b {
						t.Errorf("%s reads differently from Budget:\n%s\n%s", c, a, b)
					}
				}
				for _, part := range []string{"xl/worksheets/sheet3.xml", "xl/worksheets/sheet4.xml"}[:len(tc.copies)] {
					for _, kind := range []string{"worksheet.empty-container", "worksheet.style-range"} {
						if !slices.ContainsFunc(r.Hazards, func(h plan.Hazard) bool { return h.Kind == kind && h.ID == part && !h.New }) {
							t.Errorf("no pre-existing %s hazard on %s: %+v", kind, part, r.Hazards)
						}
					}
				}
			})
		}
	})
}

// TestSheetDuplicateCarriesDefectsRecalc: with --recalc the second
// gate (over LibreOffice's values) lets the copy carry its source's
// defects too. Only with DD_SOFFICE.
func TestSheetDuplicateCarriesDefectsRecalc(t *testing.T) {
	bin := os.Getenv("DD_SOFFICE")
	if bin == "" {
		t.Skip("DD_SOFFICE is not set")
	}
	xlsxtest.Skip(t, func() {
		b := defectBook()
		b.Sheets[0].Rows = `<row r="1"><c r="A1" s="5"><v>1</v></c><c r="B1"><f>A1+1</f></c></row>`
		out := filepath.Join(t.TempDir(), "out.xlsx")
		if _, err := Run(writeBook(t, b), dupPlan("Budget", "Copy", ""), Options{Out: out, Recalc: &RecalcOptions{Soffice: bin}}); err != nil {
			t.Fatalf("sheet.duplicate --recalc of a sheet with the input's own defects: %v", err)
		}
	})
}
