package apply

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// Documents with defects (contract §10): a defect elsewhere never
// blocks; only the op's own target is unreadable_target (designer rows;
// frozen).

func TestDefectsElsewhereNeverBlock(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{
			{Name: "Good", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>`},
			{Name: "Bad", Rows: `<row r="2"/><row r="1"/>`}, // rows out of order
		}}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Good!B1"), Value: ops.Num(2)}), Options{DryRun: true}); err != nil {
			t.Errorf("an edit of a good sheet was blocked: %v", err)
		}
		_, err = Run(in, ops.NewPlan(&ops.CellSet{At: ops.AtCell("Bad!B1"), Value: ops.Num(2)}), Options{DryRun: true})
		var e *cli.Error
		if !errors.As(err, &e) || e.Code != cli.CodeUnreadableTarget || e.Path != "ops[0].at" || e.Detail == "" {
			t.Errorf("an edit of the bad sheet: %v", err)
		}
	})
}

// TestDefectMovedBySheetReorder: a duplicate name the input already has
// in a sheet's scope stays the same defect when sheet.reorder moves
// that sheet and renumbers its localSheetId (libreoffice tdf100034.xlsx
// stores _xlnm.Print_Area twice for its second sheet): never blocked.
func TestDefectMovedBySheetReorder(t *testing.T) {
	xlsxtest.Skip(t, func() {
		b := xlsxtest.Book{
			DefinedNames: `<definedName name="_xlnm.Print_Area" localSheetId="1">B!$A$1</definedName><definedName name="_xlnm.Print_Area" localSheetId="1">B!$A$1</definedName>`,
			Sheets:       []xlsxtest.Sheet{{Name: "A"}, {Name: "B"}},
		}
		in, err := b.Write(t.TempDir(), "in.xlsx")
		if err != nil {
			t.Fatal(err)
		}
		if _, err := Run(in, ops.NewPlan(&ops.SheetReorder{At: ops.AtSheet("sheet:A"), To: ops.AtSheet("sheet:B"), Position: ops.After}), Options{DryRun: true}); err != nil {
			t.Errorf("moving a sheet past one with a duplicate name: %v", err)
		}
		// A duplicate the plan makes is still refused.
		_, err = Run(in, ops.NewPlan(&ops.NameAdd{Name: "X", RefersTo: "=1"}, &ops.NameAdd{Name: "x", RefersTo: "=2"}), Options{DryRun: true})
		if err == nil {
			t.Error("a new duplicate name was not refused")
		}
	})
}
