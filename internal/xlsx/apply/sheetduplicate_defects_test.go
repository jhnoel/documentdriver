package apply

import (
	"errors"
	"os"
	"path/filepath"
	"slices"
	"strings"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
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

// danglingSource returns a workbook with two dxfs entries and one shared
// string whose sheet Budget holds tail after sheetData and rows in it,
// and a clean sheet Other: the source of the dangling-reference copies
// (rulings C17, C18).
func danglingSource(rows, tail string) xlsxtest.Book {
	if rows == "" {
		rows = `<row r="1"><c r="A1"><v>1</v></c></row><row r="2"><c r="A2"><v>2</v></c></row>`
	}
	return xlsxtest.Book{Dxfs: cfDxfs[:2], SST: []string{"<t>one</t>"}, Sheets: []xlsxtest.Sheet{
		{Name: "Budget", Rows: rows, Tail: tail},
		{Name: "Other", Rows: `<row r="1"><c r="A1"><v>2</v></c></row>`},
	}}
}

// The dangling references of rulings C17 and C18, each in a sheet
// Budget built by danglingSource, with the finding kind the gate
// reports it as.
var danglingCopyCases = []struct {
	name, rows, tail, kind string
}{
	{"cfRule dxfId past dxfs", "", `<conditionalFormatting sqref="A1:A5"><cfRule type="duplicateValues" dxfId="9" priority="1"/></conditionalFormatting>`, "worksheet.dxf-range"},
	{"colorFilter dxfId past dxfs", "", `<autoFilter ref="A1:A2"><filterColumn colId="0"><colorFilter dxfId="9"/></filterColumn></autoFilter>`, "worksheet.dxf-range"},
	{"sortCondition dxfId past dxfs", "", `<sortState ref="A1:A2"><sortCondition ref="A1:A2" sortBy="cellColor" dxfId="9"/></sortState>`, "worksheet.dxf-range"},
	{"non-numeric dxfId", "", `<conditionalFormatting sqref="A1:A5"><cfRule type="duplicateValues" dxfId="x" priority="1"/></conditionalFormatting>`, "worksheet.dxf-range"},
	{"style index past cellXfs", `<row r="1"><c r="A1" s="99"><v>1</v></c></row>`, "", "worksheet.style-range"},
	{"shared string past the count", `<row r="1"><c r="A1" t="s"><v>5</v></c></row>`, "", "worksheet.sst-range"},
}

// wantCarried fails unless hazards hold a kind hazard on each part,
// not new, its detail naming the source sheet Budget (ruling C17).
func wantCarried(t *testing.T, hazards []plan.Hazard, kind string, parts ...string) {
	t.Helper()
	for _, part := range parts {
		if !slices.ContainsFunc(hazards, func(h plan.Hazard) bool {
			return h.Kind == kind && h.ID == part && !h.New && strings.Contains(h.Detail, "copied from sheet Budget")
		}) {
			t.Errorf("no pre-existing %s hazard on %s naming the source Budget: %+v", kind, part, hazards)
		}
	}
}

// TestSheetDuplicateCarriesDangling (rulings C17, C18): a copy of a
// sheet holding a reference that names no entry (a dxfId on a
// conditional format, a color filter or a sort condition, numeric or
// not; a style index past cellXfs; a shared-string index past the
// strings) applies; the copy reads as its source and the reference is
// a hazard on the copy, new false, its detail naming the source sheet.
// A copy of the copy carries it too, budgeted by the input's source.
func TestSheetDuplicateCarriesDangling(t *testing.T) {
	xlsxtest.Skip(t, func() {
		for _, tc := range danglingCopyCases {
			t.Run(tc.name, func(t *testing.T) {
				src := writeBook(t, danglingSource(tc.rows, tc.tail))
				data, err := os.ReadFile(src) //nolint:gosec // test file
				if err != nil {
					t.Fatal(err)
				}
				out := filepath.Join(t.TempDir(), "out.xlsx")
				p := dupPlan("Budget", "Copy", "", &ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Copy")), Name: "Copy2"})
				r, err := Run(src, p, Options{Out: out})
				if err != nil {
					t.Fatalf("sheet.duplicate of a sheet with a dangling reference: %v", err)
				}
				written, err := os.ReadFile(out) //nolint:gosec // test output
				if err != nil {
					t.Fatal(err)
				}
				for _, c := range []string{"Copy", "Copy2"} {
					if a, b := sheetLook(t, written, c), sheetLook(t, data, "Budget"); a != b {
						t.Errorf("%s reads differently from Budget:\n%s\n%s", c, a, b)
					}
				}
				wantCarried(t, r.Hazards, tc.kind, "xl/worksheets/sheet3.xml", "xl/worksheets/sheet4.xml")
			})
		}
	})
}

// TestSheetDuplicateDanglingBudget (ruling C17): the copy may hold
// what its source held in the input and no more. A plan that copies
// a sheet whose row 1 and cell A1 name cellXfs entry 99 and then
// writes B1 in the copy (which takes the row's style, a third naming)
// is invalid_output; one that deletes the copy again writes nothing and
// reports no hazard.
func TestSheetDuplicateDanglingBudget(t *testing.T) {
	xlsxtest.Skip(t, func() {
		src := writeBook(t, danglingSource(`<row r="1" s="99" customFormat="1"><c r="A1" s="99"><v>1</v></c></row>`, ""))
		out := filepath.Join(t.TempDir(), "out.xlsx")
		_, err := Run(src, dupPlan("Budget", "Copy", "", &ops.CellSet{At: ops.AtCell("Copy!B1"), Value: ops.Num(2)}), Options{Out: out})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeInvalidOutput {
			t.Errorf("a second out-of-range index in the copy: %v, want invalid_output", err)
		} else if !strings.Contains(e.Detail, "worksheet.style-range") || !strings.Contains(e.Detail, "Copy!B1") {
			t.Errorf("invalid_output detail %q, want the third style 99 at Copy!B1", e.Detail)
		}
		if _, serr := os.Stat(out); !errors.Is(serr, os.ErrNotExist) {
			t.Error("a refused plan wrote a file")
		}
		for _, tc := range danglingCopyCases {
			src := writeBook(t, danglingSource(tc.rows, tc.tail))
			res, _ := runPlan(t, src, &ops.SheetDuplicate{At: ops.AtSheet(model.SheetID("Budget")), Name: "Copy"}, &ops.SheetDelete{At: ops.AtSheet(model.SheetID("Copy"))})
			wantNoOp(t, tc.name+": duplicate then delete", res)
			if len(res.Hazards) != 0 {
				t.Errorf("%s: duplicate then delete reports %+v", tc.name, res.Hazards)
			}
		}
	})
}
