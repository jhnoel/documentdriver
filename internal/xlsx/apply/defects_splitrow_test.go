package apply

import (
	"errors"
	"testing"

	"github.com/jhnoel/documentdriver/internal/cli"
	"github.com/jhnoel/documentdriver/internal/xlsx/ops"
	"github.com/jhnoel/documentdriver/internal/xlsx/xlsxtest"
)

// TestSplitRowRefused: edits that a row with another element between its
// cells has no place for are unreadable_target at the operation that
// first edited the row; a row nested in a row is such an element.
func TestSplitRowRefused(t *testing.T) {
	set := func(at string) ops.Spec { return &ops.CellSet{At: ops.AtCell(at), Value: ops.Num(2)} }
	for _, c := range []struct {
		name, row string
		plan      []ops.Spec
	}{
		{"value element, new cells", `<row r="5"><c r="A5"/><v>1</v><c r="C5"/></row>`, []ops.Spec{set("S!A1"), set("S!C5"), set("S!D5")}},
		{"value element, row height", `<row r="5"><c r="A5"/><v>1</v><c r="C5"/></row>`, []ops.Spec{set("S!A1"), &ops.RowFormat{At: ops.AtRows("S!5:5"), Height: ops.Ptr(30.0)}}},
		{"nested row, new cells", `<row r="5"><c r="A5"/><row r="6"><c r="A6"/></row><c r="C5"/></row>`, []ops.Spec{set("S!A1"), set("S!C5"), set("S!D5")}},
		{"empty cells, one range", `<row r="5"><c r="A5"/><v>1</v><c r="C5"/></row>`, []ops.Spec{set("S!A1"), &ops.RangeFormat{At: ops.AtRange("S!A5:D5"), Bold: ops.Ptr(true)}}},
	} {
		t.Run(c.name, func(t *testing.T) {
			b := xlsxtest.Book{Sheets: []xlsxtest.Sheet{{Name: "S", Rows: `<row r="1"><c r="A1"><v>1</v></c></row>` + c.row}}}
			in, err := b.Write(t.TempDir(), "in.xlsx")
			if err != nil {
				t.Fatal(err)
			}
			_, err = Run(in, ops.NewPlan(c.plan...), Options{DryRun: true})
			var e *cli.Error
			if !errors.As(err, &e) {
				t.Fatalf("got %v, want a refusal", err)
			}
			if e.Code != cli.CodeUnreadableTarget || e.Path != "ops[1]" || e.Detail != "row 5: a cell follows content that is not a cell" {
				t.Errorf("got %s at %s: %s", e.Code, e.Path, e.Detail)
			}
		})
	}
}
